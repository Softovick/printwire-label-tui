mod render;

use std::cmp::max;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result};
use clap::{Parser, ValueEnum};
use image::{DynamicImage, GrayImage, Luma};
use printwire::Paper;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};
use ratatui::{DefaultTerminal, Frame};
use ratatui_image::picker::{Picker, ProtocolType};
use ratatui_image::protocol::StatefulProtocol;
use ratatui_image::{FilterType, Resize, StatefulImage};

use render::{LabelData, render_label};

const PAPERS: [(&str, Paper); 3] = [
    ("50 × 30 мм", printwire::LABEL_50X30),
    ("40 × 30 мм", printwire::LABEL_40X30),
    ("30 × 20 мм", printwire::LABEL_30X20),
];

#[derive(Clone, Copy, Debug, ValueEnum)]
enum ProtocolArg {
    Auto,
    Kitty,
    Iterm2,
    Sixel,
    Halfblocks,
}

#[derive(Parser, Debug)]
#[command(
    about = "Terminal label designer for MXW01 / FunPrint printers",
    version
)]
struct Args {
    /// Force a terminal image protocol. Auto queries the terminal.
    #[arg(long, value_enum, default_value_t = ProtocolArg::Auto)]
    protocol: ProtocolArg,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FieldKind {
    Text,
    Specs,
}

struct Field {
    label: &'static str,
    value: String,
    cursor: usize,
    kind: FieldKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PaperMode {
    Continuous,
    Gap,
}

#[derive(Clone, Copy)]
enum Tone {
    Info,
    Warning,
    Ok,
    Error,
}

struct App {
    picker: Picker,
    fields: Vec<Field>,
    focus: usize,
    paper_idx: usize,
    paper_mode: PaperMode,
    copies: u8,
    preview: Option<StatefulProtocol>,
    image: Option<GrayImage>,
    preview_error: Option<String>,
    status: String,
    tone: Tone,
    print_rx: Option<Receiver<Result<String>>>,
    printing: bool,
    quit: bool,
}

impl App {
    fn new(picker: Picker) -> Self {
        let fields = vec![
            Field::new("Название", "Мини-принтер MXW01", FieldKind::Text),
            Field::new(
                "Характеристики",
                "BLE 5.0 · 203 dpi;48 мм · USB-C",
                FieldKind::Specs,
            ),
            Field::new("Серийный", "MXW01-2026-0001", FieldKind::Text),
            Field::new("QR", "", FieldKind::Text),
            Field::new("Принтер", "", FieldKind::Text),
        ];
        let mut app = Self {
            picker,
            fields,
            focus: 0,
            paper_idx: 0,
            paper_mode: PaperMode::Gap,
            copies: 1,
            preview: None,
            image: None,
            preview_error: None,
            status: "Заполните поля и нажмите Ctrl+P для печати или Ctrl+S для PNG.".into(),
            tone: Tone::Info,
            print_rx: None,
            printing: false,
            quit: false,
        };
        app.refresh_preview();
        app
    }

    fn paper(&self) -> Paper {
        PAPERS[self.paper_idx].1
    }

    fn paper_name(&self) -> &'static str {
        self.paper().name
    }

    fn serial(&self) -> &str {
        &self.fields[2].value
    }

    fn label_data(&self) -> LabelData {
        LabelData {
            name: self.fields[0].value.clone(),
            specs: self.fields[1].value.replace(';', "\n"),
            serial: self.fields[2].value.clone(),
            qr: self.fields[3].value.clone(),
        }
    }

    fn refresh_preview(&mut self) {
        match render_label(&self.label_data(), self.paper()) {
            Ok(img) => {
                let dyn_img = DynamicImage::ImageLuma8(img.clone());
                self.preview = Some(self.picker.new_resize_protocol(dyn_img));
                self.image = Some(img);
                self.preview_error = None;
            }
            Err(err) => {
                self.preview = None;
                self.image = None;
                self.preview_error = Some(format!("{err:#}"));
            }
        }
    }

    fn next_focus(&mut self) {
        self.focus = (self.focus + 1) % 8;
    }

    fn prev_focus(&mut self) {
        self.focus = (self.focus + 7) % 8;
    }

    fn edit_left(&mut self) {
        if self.focus == 5 {
            self.paper_idx = (self.paper_idx + PAPERS.len() - 1) % PAPERS.len();
            self.refresh_preview();
            return;
        }
        if self.focus == 6 {
            self.paper_mode = match self.paper_mode {
                PaperMode::Continuous => PaperMode::Gap,
                PaperMode::Gap => PaperMode::Continuous,
            };
            return;
        }
        if self.focus == 7 {
            self.copies = self.copies.saturating_sub(1).max(1);
            return;
        }
        if let Some(field) = self.fields.get_mut(self.focus) {
            field.cursor = prev_boundary(&field.value, field.cursor);
        }
    }

    fn edit_right(&mut self) {
        if self.focus == 5 {
            self.paper_idx = (self.paper_idx + 1) % PAPERS.len();
            self.refresh_preview();
            return;
        }
        if self.focus == 6 {
            self.paper_mode = match self.paper_mode {
                PaperMode::Continuous => PaperMode::Gap,
                PaperMode::Gap => PaperMode::Continuous,
            };
            return;
        }
        if self.focus == 7 {
            self.copies = max(1, self.copies.saturating_add(1));
            return;
        }
        if let Some(field) = self.fields.get_mut(self.focus) {
            field.cursor = next_boundary(&field.value, field.cursor);
        }
    }

    fn edit_home(&mut self) {
        if let Some(field) = self.fields.get_mut(self.focus) {
            field.cursor = 0;
        }
    }

    fn edit_end(&mut self) {
        if let Some(field) = self.fields.get_mut(self.focus) {
            field.cursor = field.value.len();
        }
    }

    fn insert_char(&mut self, ch: char) {
        if self.focus >= self.fields.len() {
            return;
        }
        let field = &mut self.fields[self.focus];
        field.value.insert(field.cursor, ch);
        field.cursor += ch.len_utf8();
        self.refresh_preview();
    }

    fn backspace(&mut self) {
        if self.focus >= self.fields.len() {
            return;
        }
        let field = &mut self.fields[self.focus];
        if field.cursor == 0 {
            return;
        }
        let prev = prev_boundary(&field.value, field.cursor);
        field.value.replace_range(prev..field.cursor, "");
        field.cursor = prev;
        self.refresh_preview();
    }

    fn delete(&mut self) {
        if self.focus >= self.fields.len() {
            return;
        }
        let field = &mut self.fields[self.focus];
        if field.cursor >= field.value.len() {
            return;
        }
        let next = next_boundary(&field.value, field.cursor);
        field.value.replace_range(field.cursor..next, "");
        self.refresh_preview();
    }

    fn save_png(&mut self) {
        let Some(img) = &self.image else {
            self.set_status("Нет макета: исправьте ошибку в полях.", Tone::Error);
            return;
        };
        let dir = Path::new("labels");
        if let Err(err) = std::fs::create_dir_all(dir) {
            self.set_status(format!("Не удалось создать labels/: {err}"), Tone::Error);
            return;
        }
        let path = dir.join(format!("{}.png", file_stem(self.serial())));
        let dyn_img = DynamicImage::ImageLuma8(img.clone());
        match dyn_img.save(&path) {
            Ok(()) => self.set_status(
                format!(
                    "Сохранено: {} · printwire image --paper {} --fit none --dither none {}",
                    path.display(),
                    self.paper_name(),
                    path.display()
                ),
                Tone::Ok,
            ),
            Err(err) => self.set_status(format!("Ошибка сохранения: {err}"), Tone::Error),
        }
    }

    fn start_print(&mut self) {
        if self.printing {
            self.set_status("Печать уже идёт…", Tone::Info);
            return;
        }
        let Some(img) = self.image.clone() else {
            self.set_status("Нет макета: исправьте ошибку в полях.", Tone::Error);
            return;
        };
        let paper = self.paper();
        let copies = self.copies;
        let continuous = self.paper_mode == PaperMode::Continuous;
        let address = self.fields[4].value.trim().to_string();
        let address = if address.is_empty() {
            None
        } else {
            Some(address)
        };
        let (tx, rx) = mpsc::channel();
        self.print_rx = Some(rx);
        self.printing = true;
        self.set_status("Подключаюсь к принтеру…", Tone::Info);

        thread::spawn(move || {
            let result = (|| -> Result<String> {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .context("tokio runtime")?;
                rt.block_on(async move {
                    let printer =
                        printwire::Printer::open(address.as_deref(), Duration::from_secs(20))
                            .await?;
                    let opts = printwire::ImageOptions {
                        fit: printwire::Fit::Exact,
                        dither: printwire::Dither::None,
                        threshold: 128,
                        ..Default::default()
                    };
                    if continuous {
                        let stacked = stack_labels(&img, copies, paper.gap);
                        let paper = printwire::Paper {
                            name: "batch",
                            width_mm: paper.width_mm,
                            printable_width: paper.printable_width,
                            label_height: 0,
                            gap: 0,
                        };
                        let img = DynamicImage::ImageLuma8(stacked);
                        let job = printwire::Job {
                            feed: -1,
                            ..printwire::Job::new(paper)
                        };
                        printer.print_image(&img, &opts, job).await?;
                    } else {
                        let img = DynamicImage::ImageLuma8(img);
                        for _ in 0..copies {
                            printer
                                .print_image(&img, &opts, printwire::Job::new(paper))
                                .await?;
                        }
                    }
                    printer.close().await?;
                    let mode = if continuous {
                        "непрерывная"
                    } else {
                        "с зазорами"
                    };
                    Ok(format!("Напечатано этикеток: {copies} ({mode})"))
                })
            })();
            let _ = tx.send(result);
        });
    }

    fn start_calibrate(&mut self) {
        if self.paper_mode != PaperMode::Gap {
            self.set_status("Калибровка нужна только для ленты с зазорами.", Tone::Error);
            return;
        }
        if self.printing {
            self.set_status("Принтер занят…", Tone::Info);
            return;
        }
        let address = self.fields[4].value.trim().to_string();
        let address = if address.is_empty() {
            None
        } else {
            Some(address)
        };
        let (tx, rx) = mpsc::channel();
        self.print_rx = Some(rx);
        self.printing = true;
        self.set_status("Калибровка: нужна лента с зазорами…", Tone::Info);

        thread::spawn(move || {
            let result = (|| -> Result<String> {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .context("tokio runtime")?;
                rt.block_on(async move {
                    let printer =
                        printwire::Printer::open(address.as_deref(), Duration::from_secs(20))
                            .await?;
                    printer.calibrate().await?;
                    printer.close().await?;
                    Ok("Калибровка завершена".to_string())
                })
            })();
            let _ = tx.send(result);
        });
    }

    fn poll_print(&mut self) {
        let Some(rx) = &self.print_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(msg)) => {
                self.print_rx = None;
                self.printing = false;
                self.set_status(msg, Tone::Ok);
            }
            Ok(Err(err)) => {
                self.print_rx = None;
                self.printing = false;
                self.set_status(format!("{err:#}"), Tone::Error);
            }
            Err(TryRecvError::Disconnected) => {
                self.print_rx = None;
                self.printing = false;
                self.set_status("Поток печати завершился без ответа.", Tone::Error);
            }
            Err(TryRecvError::Empty) => {}
        }
    }

    fn set_status(&mut self, text: impl Into<String>, tone: Tone) {
        self.status = text.into();
        self.tone = tone;
    }

    fn handle_key(&mut self, key: KeyEvent) {
        if key.kind != KeyEventKind::Press {
            return;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl {
            match key.code {
                KeyCode::Char('q') => {
                    self.quit = true;
                    return;
                }
                KeyCode::Char('s') => {
                    self.save_png();
                    return;
                }
                KeyCode::Char('p') => {
                    self.start_print();
                    return;
                }
                _ => {}
            }
        }
        match key.code {
            KeyCode::Tab | KeyCode::Down | KeyCode::Enter => self.next_focus(),
            KeyCode::F(5) => self.start_calibrate(),
            KeyCode::BackTab | KeyCode::Up => self.prev_focus(),
            KeyCode::Left => self.edit_left(),
            KeyCode::Right => self.edit_right(),
            KeyCode::Home => self.edit_home(),
            KeyCode::End => self.edit_end(),
            KeyCode::Backspace => self.backspace(),
            KeyCode::Delete => self.delete(),
            KeyCode::Char(ch) if !ctrl => self.insert_char(ch),
            _ => {}
        }
    }
}

impl Field {
    fn new(label: &'static str, value: impl Into<String>, kind: FieldKind) -> Self {
        let value = value.into();
        Self {
            label,
            cursor: value.len(),
            value,
            kind,
        }
    }
}

fn is_kitty_terminal() -> bool {
    std::env::var_os("KITTY_WINDOW_ID").is_some()
        || std::env::var("TERM")
            .map(|term| term.contains("kitty") || term.contains("ghostty"))
            .unwrap_or(false)
        || matches!(
            std::env::var("TERM_PROGRAM").as_deref(),
            Ok("ghostty") | Ok("kitty")
        )
}

fn is_konsole() -> bool {
    // Konsole implements iTerm2 inline images. Its Kitty mode lacks the
    // unicode placeholders ratatui-image needs, and its Sixel has a
    // cell-clearing bug, so iTerm2 is the safe protocol there.
    std::env::var("KONSOLE_VERSION").is_ok_and(|v| !v.is_empty())
}

fn main() -> Result<()> {
    let args = Args::parse();
    let mut terminal = ratatui::init();
    let result = run(&mut terminal, args);
    ratatui::restore();
    result
}

fn run(terminal: &mut DefaultTerminal, args: Args) -> Result<()> {
    let mut picker = Picker::from_query_stdio().unwrap_or_else(|_| Picker::halfblocks());
    let mut forced_kitty = false;
    let mut forced_iterm2 = false;
    let mut auto_halfblocks = false;
    match args.protocol {
        ProtocolArg::Auto => {
            // TERM is often "dumb" inside multiplexers/agents even when the
            // outer terminal is Kitty/Ghostty. Do not silently fall back.
            if picker.protocol_type() == ProtocolType::Halfblocks {
                if is_kitty_terminal() {
                    picker.set_protocol_type(ProtocolType::Kitty);
                    forced_kitty = true;
                } else if is_konsole() {
                    picker.set_protocol_type(ProtocolType::Iterm2);
                    forced_iterm2 = true;
                } else {
                    auto_halfblocks = true;
                }
            }
        }
        ProtocolArg::Kitty => picker.set_protocol_type(ProtocolType::Kitty),
        ProtocolArg::Iterm2 => picker.set_protocol_type(ProtocolType::Iterm2),
        ProtocolArg::Sixel => picker.set_protocol_type(ProtocolType::Sixel),
        ProtocolArg::Halfblocks => picker.set_protocol_type(ProtocolType::Halfblocks),
    }
    let mut app = App::new(picker);
    if forced_kitty {
        app.set_status(
            "Терминал не ответил на запрос; для Kitty/Ghostty включён Kitty.",
            Tone::Info,
        );
    } else if forced_iterm2 {
        app.set_status("Konsole: включён iTerm2 graphics protocol.", Tone::Info);
    } else if auto_halfblocks {
        app.set_status(
            "Превью блочное: терминал без Kitty/iTerm2/Sixel; Ctrl+S — точный PNG.",
            Tone::Warning,
        );
    }
    while !app.quit {
        terminal.draw(|frame| ui(frame, &mut app))?;
        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                app.handle_key(key);
            }
        }
        app.poll_print();
    }
    Ok(())
}

fn ui(frame: &mut Frame<'_>, app: &mut App) {
    let area = frame.area();
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(3),
        ])
        .split(area);

    let header = Paragraph::new(Line::from(vec![
        Span::styled(
            " PRINTWIRE LABEL ",
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(format!(
            "  MXW01 / FunPrint · TUI · v{} · ",
            env!("CARGO_PKG_VERSION")
        )),
        Span::styled(
            format!("{:?}", app.picker.protocol_type()),
            Style::default().fg(Color::Cyan),
        ),
    ]))
    .block(Block::default().borders(Borders::BOTTOM));
    frame.render_widget(header, rows[0]);

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(46), Constraint::Min(0)])
        .split(rows[1]);
    render_form(frame, body[0], app);
    render_preview(frame, body[1], app);

    let status_color = match app.tone {
        Tone::Info => Color::Gray,
        Tone::Warning => Color::Yellow,
        Tone::Ok => Color::Green,
        Tone::Error => Color::Red,
    };
    let footer = Paragraph::new(vec![
        Line::from(Span::styled(
            format!(" {}", app.status),
            Style::default().fg(status_color),
        )),
        Line::from(Span::styled(
            " Tab/Shift+Tab — поле · ←/→ — размер/бумага/копии · Ctrl+S — PNG · Ctrl+P — печать · Ctrl+Q — выход",
            Style::default().fg(Color::DarkGray),
        )),
    ])
    .block(Block::default().borders(Borders::TOP));
    frame.render_widget(footer, rows[2]);
}

fn render_form(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray))
        .title(" ДАННЫЕ ");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines = Vec::new();
    for (i, field) in app.fields.iter().enumerate() {
        let focused = i == app.focus;
        let label = format!("{:<14}", field.label);
        let value = if focused {
            cursor_view(&field.value, field.cursor)
        } else {
            field.value.clone()
        };
        let style = if focused {
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::White)
        };
        lines.push(Line::from(vec![
            Span::styled(label, Style::default().fg(Color::DarkGray)),
            Span::styled(value, style),
        ]));
        if field.kind == FieldKind::Specs {
            lines.push(Line::from(Span::styled(
                "  строки разделяйте символом ;",
                Style::default().fg(Color::DarkGray),
            )));
        }
    }

    lines.push(Line::from(""));
    let paper_focused = app.focus == 5;
    lines.push(Line::from(vec![
        Span::styled("Размер        ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            format!("{:<12} ←/→", PAPERS[app.paper_idx].0),
            if paper_focused {
                Style::default().fg(Color::Black).bg(Color::Cyan)
            } else {
                Style::default().fg(Color::White)
            },
        ),
    ]));
    let mode_focused = app.focus == 6;
    let mode = match app.paper_mode {
        PaperMode::Continuous => "Непрерывная",
        PaperMode::Gap => "С зазорами",
    };
    lines.push(Line::from(vec![
        Span::styled("Бумага        ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            format!("{mode:<12} ←/→"),
            if mode_focused {
                Style::default().fg(Color::Black).bg(Color::Cyan)
            } else {
                Style::default().fg(Color::White)
            },
        ),
    ]));
    let copies_focused = app.focus == 7;
    lines.push(Line::from(vec![
        Span::styled("Копии         ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            format!("{:<12} ←/→", app.copies),
            if copies_focused {
                Style::default().fg(Color::Black).bg(Color::Cyan)
            } else {
                Style::default().fg(Color::White)
            },
        ),
    ]));
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "F5 — калибровка ленты с зазорами",
        Style::default().fg(Color::DarkGray),
    )));
    lines.push(Line::from(Span::styled(
        "PNG: labels/<serial>.png",
        Style::default().fg(Color::DarkGray),
    )));
    lines.push(Line::from(Span::styled(
        "Печать из CLI:",
        Style::default().fg(Color::DarkGray),
    )));
    lines.push(Line::from(Span::styled(
        format!(
            "printwire image --paper {} \\\n  --fit none --dither none FILE",
            app.paper_name()
        ),
        Style::default().fg(Color::DarkGray),
    )));

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}

fn render_preview(frame: &mut Frame<'_>, area: Rect, app: &mut App) {
    let title = format!(
        " МАКЕТ {}×{} ",
        app.paper().printable(),
        app.paper().label_height
    );
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray))
        .title(title);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if let Some(err) = &app.preview_error {
        frame.render_widget(Clear, inner);
        frame.render_widget(
            Paragraph::new(format!("Не помещается:\n{err}"))
                .style(Style::default().fg(Color::Red))
                .wrap(Wrap { trim: true }),
            inner,
        );
        return;
    }
    let Some(protocol) = &mut app.preview else {
        frame.render_widget(Paragraph::new("Нет макета"), inner);
        return;
    };
    frame.render_widget(Clear, inner);
    frame.render_widget(
        Block::default().style(Style::default().bg(Color::White)),
        inner,
    );
    frame.render_stateful_widget(
        StatefulImage::<StatefulProtocol>::default()
            .resize(Resize::Scale(Some(FilterType::Nearest))),
        inner,
        protocol,
    );
}

fn cursor_view(value: &str, cursor: usize) -> String {
    let cursor = cursor.min(value.len());
    format!("{}▏{}", &value[..cursor], &value[cursor..])
}

fn prev_boundary(value: &str, cursor: usize) -> usize {
    value[..cursor.min(value.len())]
        .char_indices()
        .last()
        .map(|(i, _)| i)
        .unwrap_or(0)
}

fn next_boundary(value: &str, cursor: usize) -> usize {
    let cursor = cursor.min(value.len());
    value[cursor..]
        .chars()
        .next()
        .map(|c| cursor + c.len_utf8())
        .unwrap_or(cursor)
}

fn file_stem(serial: &str) -> String {
    let name: String = serial
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let name = name.trim_matches('_');
    if name.is_empty() {
        "label".into()
    } else {
        name.chars().take(40).collect()
    }
}

fn stack_labels(img: &GrayImage, copies: u8, gap: usize) -> GrayImage {
    let copies = copies.max(1) as usize;
    let width = img.width();
    let height = img.height() as usize;
    let total = height * copies + gap * (copies - 1);
    let mut out = GrayImage::from_pixel(width, total as u32, Luma([255]));
    for i in 0..copies {
        image::imageops::replace(&mut out, img, 0, (i * (height + gap)) as i64);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    #[test]
    fn ui_renders_without_panicking() {
        let mut app = App::new(Picker::halfblocks());
        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|frame| ui(frame, &mut app)).unwrap();
        let buffer = terminal.backend().buffer();
        let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();
        assert!(text.contains("Бумага"));
        assert!(text.contains("С зазорами"));
    }

    #[test]
    fn stacks_copies_with_gap() {
        let img = GrayImage::from_pixel(384, 240, Luma([255]));
        let out = stack_labels(&img, 3, 16);
        assert_eq!(out.width(), 384);
        assert_eq!(out.height(), 240 * 3 + 16 * 2);
        assert_eq!(stack_labels(&img, 0, 16).height(), 240);
    }
}
