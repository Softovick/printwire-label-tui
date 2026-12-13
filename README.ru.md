# printwire-label-tui

**English:** [README.md](README.md) · **Русский**

Терминальная студия этикеток для **MXW01 / FunPrint** BLE-термопринтера.
Без браузера, HTML и JavaScript: редактируйте этикетку, смотрите её прямо в
терминале, сохраняйте PNG или печатайте сразу по BLE.

[![CI](https://github.com/softovick/printwire-label-tui/actions/workflows/ci.yml/badge.svg)](https://github.com/softovick/printwire-label-tui/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

## Возможности

- Этикетка продукта: название, характеристики, серийный номер и QR-код.
- Размеры: 50×30, 40×30 и 30×20 мм.
- Тип бумаги: непрерывный рулон или этикетки с зазорами.
- Превью через `ratatui-image`: Kitty, iTerm2 или Sixel graphics.
- `Ctrl+S` сохраняет `labels/<serial>.png` без принтера.
- `Ctrl+P` подключается к первому MXW01 и печатает текущую этикетку.
- Перенос и уменьшение текста выполняются автоматически.
- Отрисовка шрифтом Go: латиница, кириллица и греческий.

TUI использует Rust-драйвер
[`printwire-rs`](https://github.com/softovick/printwire-rs): автопоиск BLE,
статус, батарея, преобразование изображений, форматы бумаги и задания печати.

## Скриншоты

<p align="center">
  <img src="assets/tui-layout.png" alt="Макет printwire-label-tui с превью этикетки" width="900">
</p>

Макет TUI с реальным превью этикетки. В настоящем терминале этикетка
выводится через Kitty/iTerm2 graphics; без протокола остаётся halfblocks.

<p align="center">
  <img src="assets/label-50x30.png" alt="Пример этикетки 50×30 мм с QR-кодом" width="384">
</p>

Пример этикетки 50×30 мм, отрисованной тем же кодом, что используется для
печати.

## Требования

- Rust 1.86 или новее.
- Терминал с графическим протоколом для чёткого превью. Подходят Ghostty,
  Kitty, WezTerm и iTerm2; в остальных случаях остаётся блочный halfblocks.
- Для Linux нужны зависимости BLE:

```bash
sudo apt install libdbus-1-dev pkg-config bluez
sudo systemctl enable --now bluetooth
```

- Принтер MXW01 / FunPrint — только для прямой печати. Макет и PNG можно
  готовить без него.

## Установка

Готовые сборки для Linux x86_64, Windows x86_64, macOS Apple Silicon и Intel
лежат в [Releases](https://github.com/softovick/printwire-label-tui/releases).
Скачай архив для своей платформы, распакуй и запусти
`printwire-label-tui`. Сборки macOS не подписаны.

Или установка из исходников:

```bash
cargo install --git https://github.com/softovick/printwire-label-tui
printwire-label-tui
```

Или из исходников:

```bash
git clone https://github.com/softovick/printwire-label-tui
cd printwire-label-tui
cargo run --release
```

Если терминал не отвечает на запрос графического протокола, но это Ghostty:

```bash
cargo run --release -- --protocol kitty
```

Возможные значения: `auto`, `kitty`, `iterm2`, `sixel`, `halfblocks`.
`auto` сначала опрашивает терминал, а если запрос не удался и снаружи
Ghostty/Kitty (`TERM_PROGRAM=ghostty`, `KITTY_WINDOW_ID`), принудительно
включает Kitty. `halfblocks` работает в большинстве современных терминалов, но
выглядит блочно; это запасной режим.

## Управление

```text
Tab / Shift+Tab   перейти к следующему / предыдущему полю
← / →             изменить размер этикетки, тип бумаги или количество копий
Ctrl+S            сохранить PNG в labels/<serial>.png
Ctrl+P            подключиться к принтеру и напечатать
Ctrl+Q            выход
```

Характеристики вводятся одной строкой, строки разделяются `;`:

```text
BLE 5.0 · 203 dpi;48 мм · USB-C
```

На этикетке это будет две строки.

### Сохранить без принтера, печатать через CLI

Нажмите `Ctrl+S`. В статусе появится готовая команда.

CLI библиотеки ставится один раз:

```bash
cargo install --git https://github.com/softovick/printwire-rs
```

Потом сохранённый PNG отправляется так:

```bash
printwire image --paper label50x30 --fit none --dither none labels/MXW01-2026-0001.png
```

`--fit none --dither none` важны: PNG уже собран в точном размере, его нельзя
масштабировать или дизерить повторно.

### Печать сразу из TUI

Нажмите `Ctrl+P`. Поле «Принтер» можно оставить пустым — драйвер найдёт первый
MXW01, либо введите MAC-адрес. Если принтер выключен или занят приложением
FunPrint на телефоне, TUI покажет ошибку и продолжит работать.

## Качество превью

`ratatui-image` выводит этикетку графическим протоколом терминала, а не
пересэмплирует её в знакоместа. В превью используется `FilterType::Nearest`.
Сохранённое и напечатанное изображение остаётся шириной 384 точки, поэтому
модули QR не «мылятся».

Терминал умеет рисовать пиксели только через графический протокол; приложение
не может добавить ему эту возможность. У `omp` то же ограничение: в Ghostty он
резкий, потому что Ghostty поддерживает Kitty, а в терминале без протокола
деградирует.

| Терминал | Протокол | Качество |
|---|---|---|
| Ghostty, Kitty | Kitty | точное |
| WezTerm, iTerm2, Rio, Konsole | iTerm2 | точное |
| xterm с `-ti 340`, foot, mlterm | Sixel | точное |
| Alacritty, Apple Terminal, обычный conhost | halfblocks | блочное |
| Windows Terminal без Sixel/Kitty passthrough | halfblocks | блочное |
| tmux/screen без passthrough | зависит | часто блочное |

Konsole определяется по `KONSOLE_VERSION` и намеренно переключается на iTerm2:
его Kitty-режим не поддерживает Unicode placeholders, необходимые
`ratatui-image`, а Sixel некорректно очищает ячейки изображения.

Если автоопределение выбрало `halfblocks`, TUI предупреждает о приблизительном
превью. Для точного результата нажмите `Ctrl+S` или запускайте в терминале с
graphics protocol.

## Почему Rust для TUI

| Критерий | Go TUI | Rust TUI |
|---|---|---|
| Формы | Bubble Tea / Bubbles: готовые input, list и textarea | Ratatui: состояние и редактирование полей пишутся вручную |
| Картинка в TUI | Нет зрелого аналога `ratatui-image`; нужен свой Kitty/iTerm2/Sixel или `viuer`, который выводит картинку вне layout | `ratatui-image`: Kitty, iTerm2, Sixel, halfblocks и запрос font-size |
| Ghostty | Kitty-протокол нужно реализовывать самому | Поддержан явно, включая unicode placeholders |
| Печать | `printwire-go` | `printwire-rs` |
| Сборка | Один статический бинарник, простое кросс-компилирование | Компиляция дольше; на Linux нужны D-Bus-заголовки для btleplug |
| Итог | Лучше для web-форм | Выбран здесь из-за качества терминального превью |

## Структура репозитория

```text
src/main.rs    состояние TUI, ввод, фоновый поток печати
src/render.rs  рендерер этикетки: шрифт, перенос, QR, размеры бумаги
assets/        встроенный шрифт Go, его лицензия, макет TUI и примеры этикеток
Cargo.toml     манифест приложения; драйвер закреплён по git-ревизии
```

## Проверки

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

Тесты проверяют три размера этикеток, наличие краски, отказ при переполнении
текста, слишком плотный QR и smoke-тест отрисовки TUI. CI не обращается к BLE.

## Релизы

Релизы запускаются тегом; тег должен совпадать с `Cargo.toml`:

```bash
git push origin main
git tag -a v0.2.0 -m "v0.2.0"
git push origin v0.2.0
```

Workflow `Release` собирает архивы для Linux x86_64, Windows x86_64, macOS
Apple Silicon и Intel, добавляет `SHA256SUMS` и публикует GitHub Release.

## Ограничения

- Для чёткого превью нужен терминал с Kitty/iTerm2/Sixel graphics protocol.
  В остальных случаях остаётся halfblocks fallback, который не сохраняет
  детали модулей QR.
- В режиме зазоров после калибровки (F5) печать идёт по одной этикетке;
  принтер останавливается на следующем зазоре. Первую этикетку выравнивайте
  вручную.
- Перед печатью закройте FunPrint на телефоне.
- Строки характеристик вводятся через `;`, а не многострочным редактором.
- Физическая печать на реальном принтере не входит в автоматические проверки.

## Лицензия

MIT — см. [LICENSE](LICENSE). Встроенный шрифт Go покрыт
[assets/LICENSE-Go-Font.txt](assets/LICENSE-Go-Font.txt).
