# CLAUDE.md: Fizz control

Local, offline replacement for the IllumiPC web configurator, for **Redragon Fizz Magnetic
Plus**. Rust + egui, Windows first, Linux second. Public repo: https://github.com/Gert-Steyn/fizzctl
(`main`). Read this file first; update it whenever something important is learned or the roadmap
moves. `PROTOCOL.md` is the full protocol reference; this file holds context, rules and plans.

## The keyboard

- **Wired only** (USB). No battery, no wireless or tri-mode: don't build UI for those.
- VID `2E3C`, PID `C365` (normal mode). `C366`/`C367` are gamepad modes, `C368` also listed.
- Config channel: interface `MI_02`, usage page `0xFF1B`, usage `0x91`. Windows opens it with no
  driver; Linux needs `linux/70-fizz.rules` (must sort before `73-seat-late.rules`: as `99-` its `uaccess` tag came too late).
- Product code `7153USHEXYXACPARGB`, firmware `3.17.01` (built Oct 22 2025), US 60% layout, 61 keys.
- Supports: per-key RGB, polling rate (currently 8000 Hz), key calibration (calibrated). Its status
  does **not** set the RS/RKRT/DKS/dead-band/music flags, but actuation and rapid trigger via
  `0x21 / 0x18` **do** work (those flags are other features).
- **Feature survey (read-only, 2026-11-24, `fizz-probe --survey`):** SOCD supported (status
  "PRCS" flag = SOCD; one pair A+D last-input, off, toggle reported as Fn+Right Shift); macros
  supported (slot 0 empty, reads as `FF` erased flash); advanced keys answer with 40 empty slots
  and dead zones answer all-zero, but their status flags are off, so unproven; one switch type
  only (nothing to configure); profiles: **no reply** (unsupported); Win/Alt locks: flag off.
- Actuation range 0.10–3.40 mm in 0.01 mm steps (config reply `54 01 01 01 0A`). Stock setting on
  all 61 keys: actuation 1.70 mm, rapid trigger on (mode `0x0C`), sensitivity 0.51 mm.
- **No side light strip**: the side-light mode list (`0x02`) is empty. Only key lighting is shown.
- 14 lighting effects: Wave, Breathing, Neon, Twinkle, Radar, Static, Auto ripple, Striation,
  Reactive, Laser, Cross, Action response, Drip, Ripple. Brightness and speed 0–4.
- Stock key map: default layer = standard keys, Fn key stored as `01 FA`. Fn layer is all
  `00 00 00 00` ("built-in Fn action") except `\|` (slot 58) = Print Screen.

## Commands

```powershell
cargo run --release                          # the app
cargo run --bin fizz-probe                   # read-only diagnostics, prints every packet
cargo run --bin fizz-probe -- --rewrite-keymap   # backs up both layers, writes them back unchanged, verifies
cargo run --bin fizz-probe -- --rewrite-triggers # same for every key's actuation settings
cargo run --bin fizz-probe -- --rewrite-poll-rate # writes the current polling rate back, verifies
cargo run --bin fizz-probe -- --rewrite-colours [--layer 0|1]  # NOT a no-op: activates the layer and the Custom effect
cargo run --bin fizz-probe -- --apply-light 2 4 4 FF0000 000000 2 1   # set lighting: mode bri spd fg bg dir rainbow
cargo run --bin fizz-probe -- --rewrite-socd     # SOCD pairs + on/off back unchanged, verifies
cargo run --bin fizz-probe -- --profile-export f.json   # read-only: every setting to a JSON file
cargo run --bin fizz-probe -- --profile-restore f.json  # backs up current settings, then writes the file, verifying each section
cargo run --bin fizz-probe -- --profile-roundtrip       # export, write everything back, export again, compare (no net change)
cargo run --bin fizz-probe -- --survey           # read-only check of features not built yet
cargo run --bin fizz-probe -- --read-macros      # read-only: all slots + which keys use macros
cargo run --bin fizz-probe -- --macro-write-all-test  # all slots empty & unbound only: write a test macro, clear again
cargo run --bin fizz-probe -- --dump-macro <slot>     # read-only raw bytes of one slot
cargo run --bin fizz-probe -- --travel-test 3 --key 22 --allow-blocked  # live travel test on one key; only for agreed experiments
cargo test                                   # unit tests (protocol + keymap)
cargo clippy --all-targets                   # no warnings expected
```

Dev-only env vars for screenshots (not persisted): `FIZZ_DEMO=1` (simulated keyboard, `src/demo.rs`:
never opens a USB device, echoes saves back; use it for all UI work), `FIZZ_EFFECT=custom` or a mode number (show that
effect on the Lighting page), `FIZZ_CAL_DEMO=1` (calibration page shows a simulated run and sends nothing),
`FIZZ_MACRO_DEMO=1` (unsaved sample in macro slot 1), `FIZZ_RECORD=1` (start recording into
macro slot 1; used by `tools/record_test.ps1`),
`FIZZ_PAGE=keys|actuation|calibration|keytest|socd|advanced|macros|lighting|packets|settings`,
`FIZZ_THEME=dark|light`, `FIZZ_KEY=<slot>` (e.g. 66 = Caps, 22 = Esc; key mapping and actuation),
`FIZZ_LAYER=fn`.

Screenshot the running app: `powershell -File tools/screenshot.ps1 -Title "Fizz control" -Out x.png`.
On Linux (KDE): `tools/screenshot.sh out.png FIZZ_DEMO=1 FIZZ_PAGE=keys` runs the app in a hidden KWin
session, so nothing opens on the desktop.
On Windows, launch with `Start-Process`, wait ~4–5 s for it to read the keyboard, capture, `Stop-Process`.

## Code layout

| Path | What |
|---|---|
| `src/protocol.rs` | Pure packet builders/parsers, no I/O. Unit-tested. Blocked-command list lives here. |
| `src/device.rs` | `Keyboard`: open by VID/PID/usage page, send/recv, `request`, `request_pages`, `read_keymap`, `write_keymap` (acks + storing wait + read-back), `wait_until_stored`, `read_trigger_config`, `read_key_triggers`, `write_key_triggers` (grouped + read-back). |
| `src/keymap.rs` | Key catalogue (English names, wire order) and the 61-key `LAYOUT` with default actions. |
| `src/worker.rs` | Background thread owning the connection: reconnect every 1 s, muted status heartbeat every 2 s, `Request` in / `Update` out, `read_snapshot`. While a calibration session runs it polls every 30 ms instead (a heartbeat's drain would eat progress messages), refuses other requests, logs every event to `%APPDATA%\Fizz control\data\calibration\calibration-<time>.log`, and always sends the stop packet (page leave, app close, failure, cable pull). |
| `src/app.rs` | Window shell (sidebar, toolbar), Overview, Lighting, Packet log, Settings pages. |
| `src/keymap_page.rs` | Key mapping page: layer switch, picker, save. |
| `src/actuation_page.rs` | Actuation page: multi-select keys, actuation point, rapid trigger, save. |
| `src/socd_page.rs` | Snap tap (SOCD) page: on/off (immediate), key pairs with modes, save. |
| `src/macros_page.rs` | Macros page: 10 slots list + editor (play mode, steps, delays); saves all 10. Key mapping's picker offers defined macros. |
| `src/calibration_page.rs` | Calibration page: instructions, start confirmation, live green-key drawing from the keyboard's progress messages, Stop/Finish. Stops calibrating whenever the page is left. |
| `src/profile.rs` | Whole-keyboard settings file (library): `Profile` (9 optional sections, JSON, `problems()` validation, no serial number), `read(kb)`, `apply(kb, &profile)` (fixed order, lighting last, read-back per section, stops on a cable pull), UTC date helpers. |
| `src/backup.rs` | Settings page "Backup and restore": save to file, list saved files, Restore with a confirmation dialog (warns on a different keyboard model). Files in the app data folder `profiles` (Windows: `%APPDATA%\Fizz control\data\profiles`). |
| `src/recorder.rs` | Macro recorder core (egui-free, in the library): key-down/up events with timestamps become steps; keeps the macro valid (every press released, 40-step cap, releases owed reserved). `is_balanced` lives here. |
| `src/capture.rs` | egui events to HID events for the recorder: `hid_code(egui::Key)`, `key_events` (reads `physical_key`, drops auto-repeat, turns `Copy`/`Cut`/`Paste` events back into C/X/V). |
| `src/effects.rs` | What each lighting effect looks like (library, egui-free, tested): `colour(cfg, key, tick, presses)` worked out directly from the time. Our own code, modelled on the vendor preview's behaviour and timing. |
| `src/light_preview.rs` | The animated keyboard on the Lighting page: keeps time, sample presses, clicks and typing for the effects that react to keys. 30 fps (about 12% of one core; 60 fps with the first drawing code took 48%). |
| `src/keyboard_view.rs` | Shared clickable keyboard drawing (raised keycaps in an inset tray; `KeyFace` per key incl. `light` (backlight colour) and `state` rest/pressed/done, Ctrl/Shift-click to extend) and `capture_keys` (keep focus + lock Tab/arrows/Esc so key presses don't operate the UI; used by macro recording and calibration). |
| `src/neu.rs` | The design system: dark neumorphic tokens, surfaces (`raised`, `inset`, `lit`), and every control the screens use (see Design). |
| `src/demo.rs` | Simulated keyboard for `FIZZ_DEMO=1`: a made-up snapshot, and saves echoed back. |
| `src/bin/fizz-probe.rs` | CLI diagnostics and the key-map write-back test. |
| `tools/decode_app.py` | Decrypt + de-obfuscate the vendor `app.js` statically. |
| `tools/decode_config.py` | Decode vendor `config/*.json` (`WMX1:` format). |
| `tools/decode_i18n.py` | Extract the app's built-in (Chinese) UI strings (`witmod-i18n-0x7f`). |
| `tools/screenshot.ps1`, `tools/screenshot.sh` | Capture the app to PNG (Windows: the open window; Linux/KDE: hidden session). |
| `tools/record_test.ps1`, `tools/click.ps1` | UI tests with real input: type into the app (SendKeys) / click and scroll it, both only while it is the foreground window; screenshots after. |
| `assets/icon/` | App icon drawings: `fizz-control.svg` (48 px and up), `fizz-control-small.svg` (below, and the window icon); generated `fizz-control.ico`, `window.png`. |
| `tools/make_icon.py` | Rebuilds the `.ico`, `window.png` and `linux/icons/*.png` from the two drawings (needs rsvg-convert, Pillow). |
| `tools/make_appimage.sh` | Linux: packs the release build into `dist/Fizz_control-x86_64.AppImage` (git-ignored). Downloads the pinned, checksummed packer and runtime once. Uses the build PC's glibc, so a build from Gert's PC only suits recent distros. |
| `build.rs` | Puts the icon and name into the Windows `fizz-control.exe` (`winresource`); does nothing on other systems. |
| `linux/` | udev rule, menu entry, menu icons, `install-desktop.sh` (per-user menu entry + icon). |
| `backups/` | Key-map backups from `--rewrite-keymap` (git-ignored). |

## Rules

### Safety with the real keyboard
- **Never send** `0x0B` (enters the firmware bootloader), `0x14 02` (the vendor app builds the
  same bytes for "factory reset" and "read sleep timer"), or `0x21 .. 18 02` (starts the live travel
  test, which **made the keyboard drop off USB and reset** on 2026-11-24, see below).
  `protocol::cmd::is_blocked` enforces this in `Keyboard::send`; keep it that way and add any newly
  found dangerous commands there. Unblock something only for a retry Gert has agreed to.
- New command → try it **read-only first** via `fizz-probe`, then decode, then write.
- Before testing a write path on the real keyboard: back up what it holds, then do a **no-op write**
  (write back exactly what was read) and verify with a read-back, like `--rewrite-keymap`. Ask Gert
  before writes that change behaviour.
- Writes keep unknown bytes as-is (read-modify-write). Never write a layer or config assembled
  from a partial read (`parse_keymap` returns `None` on missing pages for this reason).
- Close the GUI before running the probe: both open the same HID interface.

### Design (dark neumorphic, via the `dark-neumorphic-ui` skill)
- Gert asked for this look on 2026-12-17; it replaced Graphite (`unified-ui` skill, `src/graphite.rs`).
  The skill has no egui kit, so `src/neu.rs` ports its tokens at desktop density.
- **One material:** cards, buttons and wells are the window's own colour. Depth is only shadow. Things you
  press or that hold content are `raised`; things that contain or track something are `inset`. Never add
  borders or differently coloured cards.
- **The gradient means something:** the primary button, the active choice, switches that are on, live
  data. Not decoration, and not on every row of a list. Status (green/amber/red) is a small light or ring.
- Screens use only `neu::` components and tokens: no hex colours, font sizes, radii or spacing literals.
  Use `neu::button`, `toggle`, `slider`, `picker`, `number`, `search`, `chip`, not `ui.button`, `Checkbox`,
  `Slider`, `ComboBox`, which would look flat. New reusable components go in `src/neu.rs`. Check with
  `grep -nE 'Color32::from|from_rgb|add_space\([0-9]|egui::(Button|Slider|Checkbox|ComboBox)' src/app.rs src/*_page.rs src/backup.rs`.
- One primary button per view. Write labels in sentence case, verb first; `neu` uppercases buttons and
  captions when drawing, and screen readers still get the original text. Lucide icons only.
- Labels on lit keys keep the theme's one text colour (Gert, 2026-12-17: switching between black and white
  looked strange). A soft edge behind them (`neu::backlit_text_edge`) keeps them readable.
- The light theme is our own addition (the style is dark only): same shapes, light tokens. Fresh
  installs start in Dark; a saved choice is kept.
- Fonts: **Montserrat** (Regular, Medium, SemiBold, Bold; Bold only for `Type::Display`) and JetBrains Mono,
  static TTFs in `assets/fonts`, loaded in `src/main.rs`. Montserrat is from the official repo's tag `v7.222`
  (SIL OFL, licence next to the files). It replaced Inter on 2026-12-17 and is wider, so check 940x620.
- App icon (2026-12-17): a lit gradient key in a charcoal tray with three "fizz" bubbles. Edit the SVGs in
  `assets/icon`, never the generated files, then run `tools/make_icon.py` and look at 16 px as well.
- Page content goes inside `neu::scroll`, which reaches into the page padding so shadows aren't clipped.
  Key mapping, Packet log and Lighting place it themselves: they fill the window and scroll only a part.
- `setting_row` uses `Sides::shrink_left().wrap()`: the control is laid out first and a long
  description wraps instead of widening the card (a long one used to push cards off-screen).
- Always look at the result (screenshots in dark **and** light, and at 940x620) before calling UI work done.

### Repo
- Public repo. **Don't commit** the saved vendor web page (`Online Keyboard Driver*`, git-ignored),
  decoded vendor JS, `backups/`, or anything with the keyboard's serial number.
- `feeders-2026-11-24.yaml` in the project root is an unrelated TVM802 pick-and-place export. Gert
  knows; leave it untracked and untouched.
- Commit only when Gert asks. Commit messages end with the Co-Authored-By line.

## egui 0.37 gotchas (learned the hard way)
- `ui.set_max_width(w)` **sets** the width, it doesn't cap it. Use
  `ui.set_max_width(ui.available_width().min(w))`.
- `ui.with_layout(..)` claims all remaining height. For left/right rows use `egui::Sides`
  (centres both sides; row height = taller side). `setting_row` uses it.
- `ui.horizontal` inherits right-to-left from its parent: inside `Sides`' right side, items come out
  reversed. `segmented` compensates by reversing when `ui.layout().prefer_right_to_left()`.
- `ui.vertical` inside a centred row pins to the top; add a lone label directly to centre it.
- `Ui::id()` is deprecated → `scope_id()`. App trait is `fn ui(&mut self, ui, frame)`; panels are
  `egui::Panel::left/top(..).show(ui, ..)`.
- Give each page's `ScrollArea` an `id_salt`, or pages share (and persist) one scroll offset.
- `Label::wrap()` to wrap long text (the packet log's hex lines). Labels inside `ui.horizontal`
  don't wrap by default: one long message stretched a whole column past the window edge (the
  banner now wraps explicitly).
- **Keyboard events (egui 0.37 / egui-winit):** `Event::Key` is emitted for *every* key including
  lone Shift/Ctrl/Alt/Win with left/right (`Key::ShiftLeft`, ...), CapsLock, PrintScreen, Menu.
  `physical_key` is the key position (what HID codes mean), `key` is logical-or-physical. Auto-repeat
  has `repeat: true`. Ctrl+C/X/V (and on Windows Shift+Del, Ctrl+Insert, Shift+Insert) arrive as
  `Event::Copy/Cut/Paste` with **no** key-down event (the key-up still arrives), so recording must
  turn those back into C/X/V. Numpad digits arrive as top-row digits. To get Tab/arrows/Esc as
  events instead of focus movement, keep focus on a `Sense::focusable_noninteractive()` widget
  and call `memory.set_focus_lock_filter(id, EventFilter{..all true..})` every frame.
- `Id::new` is deprecated; use `ui.make_persistent_id(salt)`.
- **Gradients and inner shadows** don't exist in egui: `neu.rs` builds vertex-coloured meshes from an outline
  (`fill`, `bands`, `line`). All shapes share the font texture, so they still batch.
- To paint behind something whose size isn't known yet: `painter.add(Shape::Noop)`, lay it out, then
  `painter.set(idx, shape)`. `neu::card`, `picker` and `number` work this way.
- `Modal` ignores `spacing.window_margin`: pass it a `Frame`. `TextEdit::frame` replaces `margin`, so put the
  margin in the frame. Setting a style inside a combo box menu resets its no-wrap mode.
- eframe names the settings folder after `app_id`. The id is `fizz-control` (Wayland finds the icon by it,
  through `fizz-control.desktop`), so `main.rs` pins `persistence_path` to the old "Fizz control" folder.
- On Windows eframe overrides the exe icon with its own "e" unless `with_icon` is set, and scales that one
  picture for both taskbar and title bar.
- The window size is persisted, so a screenshot can come out at the previous run's size
  (`tools/screenshot.sh` uses a fresh data folder).

## Tooling gotchas
- PowerShell variables are **case-insensitive**: `$s` overwrites `$S`.
- Bash heredocs through the tool can mangle backslashes (`'\\'`, `\n`). For scripts with
  backslashes, write a file with the Write tool and run it instead of inlining.
- **Testing UI with real input** (PowerShell): `SendKeys.SendWait` works but its arrow keys lack
  the extended flag, so Windows/winit see them as numpad 4/6/8/2; use `keybd_event(vk, scan, 0x1)`
  (extended) for real arrows. Always check the foreground window title before sending input.
  `AppActivate(pid)` + `SetForegroundWindow` brings the app forward; `MoveWindow` resizes it. The
  screen work area is 1920x1032, so use mouse-wheel scrolling to see long pages.
- UI tests: `tools/click.ps1` only acts while "Fizz control" is the foreground window, and it
  refused to act when Gert's Chrome took focus (verified 2026-11-24): re-activate the app first
  (`AppActivate` + `SetForegroundWindow`). Never start a second app instance before closing the first:
  `tools/screenshot.ps1` grabs the first window with that title.
- Windows Store Python can't see `%APPDATA%\Roaming` (it is virtualized): copy files out with
  PowerShell before reading them from Python.
- Windows PowerShell 5.1 `Set-Content -Encoding utf8` writes a UTF-8 byte-order mark; the profile
  loader strips it (Notepad does the same).
- Reading the vendor JS: never execute it; `tools/decode_app.py` works statically. Run Python on
  downloaded files with `python -I`.
- hidapi on Windows prefixes input reports with the report ID (64 bytes); `Keyboard::recv` strips it.

## Protocol essentials (full detail in PROTOCOL.md)
- Report ID `0x01`, 63 data bytes, both ways. `[cmd, sub, pageHi, pageLo, len, payload…]`.
  No checksum, no handshake. Bytes after `len` are stale: always honour `len`.
- Status `0x01`; product info `0x0D` (2 pages: identity CSV, build date); serial `0x15`;
  poll rate `0x21 [4]=1 [5]=9` → `[6]` 1/2/4/8 = 1/2/4/8 kHz; set = `0x21 [5]=9 [6]=1 [7]=rate`.
- Lighting `0x07` (keys) / `0x08` (side): read `[1]=1`; write `[4]=0x0E` + mode, brightness, speed,
  fg RGB, bg RGB, direction, rainbow, power, timer. Mode list `0x0A`/`0x02`, trailer `A5 5A spd bri`.
  Mode numbers index the vendor preview table (10 = Custom, 100 = Music).
- Key map `0x18`: read `[1]=0x80/0x82`, write `[1]=0x00/0x02`, 132 slots × 4 bytes, 10 pages of 56.
  Slot `[kind, code, arg1, arg2]`; kinds in `keymap::kind`. Mouse (`0x12`) is byte-swapped on the wire.
  **Write verified on the real keyboard 2026-11-24**: 10/10 pages acked, read-back identical,
  storing flag never seen (save finishes within the 250 ms settle).
- Actuation `0x21 [4]=0x18`: config `[5]=4` → `[6]|[9]<<8` max steps, `[7]` unit (÷100, or ÷1000 if
  high-precision), `[8]` RT unit, `[10]` min steps. Per key `[5]=5 [6]=row [7]=col` → mode `[6]`,
  travel `[7]|[11]<<8`, press `[9]|[13]<<8`, release `[10]|[14]<<8`, echoes row/col at `[15]`/`[16]`.
  Write: `[5]=mode`, 22-byte column bitmap at `[6..28]` (bit = row), then `t t p r` low bytes and
  `t t p r` high bytes at `[28..36]`. One packet sets any number of keys; no ack, so read back.
  Modes: `0` fixed, `0x0C` RT single sensitivity (release = press), `0x0D` RT split, `0x01` legacy RT.
  **No-op write verified 2026-11-24** (1 packet for all 61 keys, read-back identical).
- SOCD `0x24`: pairs read `[1]=1` (2 pages × 10 slots of `state mode key1 key2`; state 0 or
  `07 FF FF FF` = empty), write `[1]=0` same layout (acked `[24 00]`); on/off read `[1]=2` →
  payload `[0]` on, `[4] [5]` = toggle keys (`FA E5`); set `[1]=3 [4]=1 [5]=on`. Modes: 0 last
  input wins, 1 key 1 priority (vendor default), 2 key 2 priority, 3 neutral. No-op write of pairs
  and on/off verified 2026-11-24; writing pairs does **not** turn SOCD on, and touched nothing else.
- **Macros `0x19` (2026-11-24):** 10 slots × 256 bytes (5 pages of 58), read `[1]=0x80+slot`,
  write `[1]=slot` (each page confirmed `[19, slot]`). Header `[index, play, 0, 4×steps, countHi,
  countLo, 0, 0]`, then steps `[code, press<<4 | mouse, delayHi, delayLo]` (delay = wait *after*
  the step, ms). Play: 0 once, 1 N times (1–99), 2 toggle, 3 while held. Key binding: key-map
  `[0x10, key's own hid, macro slot, 0]`. **Writes program flash without erasing**: a single-slot
  write only works on an erased (FF) slot (bits can only go 1→0). Writing **all 10 slots in order
  from slot 0** (what the vendor app always does) works both ways, so the app must always save all
  10 together. Writing an `FF` header is ignored; `19 03 .. .. idx` ("delete") did not erase.
  Verified with `--macro-write-all-test` (all slots empty, no key bound; left empty afterwards).
- **Calibration `0x21 [4]=0x18 [5]=8` (verified on the real keyboard 2026-11-24):** start `[6]=0`,
  stop `[6]=1`. The keyboard acknowledges the start within ~30 ms with an empty progress message, then
  pushes a progress message `21 00 00 00 18 08 01 <22-byte bitmap>` whenever a key completes (bit =
  row, byte = column, **cumulative**: each message lists every key done so far; 62 messages for 61
  keys), and when all keys are done it sends `[6]=0` **Finished by itself** (it also carries the final
  bitmap). Failed would be `[6]=2|4` (never seen). Stop after Finished was accepted and the keyboard
  kept answering normally. Gert's run: one pass over the keys took 28 s. The single-key variant
  `[5]=7 row col` and "any key" `[5]=0x0F` use the same layout and are unused. The vendor app says 2-3 presses per key, but it also shows a key as complete after one press, and Gert
  calibrated with a single press per key and noticed no inaccuracy, so one pass is fine (his call, 2026-11-24). The session log of that run is the reference for the timings.
- Polling rate write `0x21 [5]=9 [6]=1 [7]=1|2|4|8` (no reply; read back). No-op write verified
  2026-11-24 (8000 → 8000).
- **Live travel test incident (2026-11-24):** `0x21 [4]=0x18 [5]=2` + all 61 keys in the bitmap
  (byte-identical to the vendor app's `openTriggerTest`) made the keyboard stream ~5 reports
  (`21 00 00 00 03 01 row col lo hi`, idle keys at 0–16 steps), then **drop off USB**: Windows logged
  "surprise removed as it is reported as missing on the bus" (Kernel-PnP 1010). It re-enumerated by
  itself; all settings were intact afterwards (checked read-only). Stop (`[5]=3`) could not be sent.
  Not yet known whether it's the full bitmap, a missing host heartbeat, or a firmware bug.
- **Vendor live key test, captured from the vendor page (2026-11-24, `tools/capture_vendor_hid.js`,
  Gert pasted the output):** the page sends exactly our start packet (`21 00 00 00 18 02 00 02`, all
  keys in the bitmap) and the same stop (`[5]=3`). What differs from our first attempt: it reads the
  actuation settings first, sends a **status request (`01`) every 1 s during the test without
  discarding other input**, and reads the stream continuously. So the first reset was probably a
  missing heartbeat or a drain that ate/starved the stream, not the bitmap itself (unproven). Built to
  match: `Keyboard::start_travel_test` / `heartbeat` / `poll_travel` / `stop_travel_test`, probe
  `--travel-session <secs>` (all keys, 1 s heartbeat, always stops, checks the keyboard answers), and
  the worker's `TravelSession` (5 ms poll, 16 ms batches to the UI, stops on page leave, close, error).
  **Result (Gert's run, 15 s, all 61 keys in the bitmap): stable.** 359 reports (up to 112/s), keys
  Back/F/G/H/J seen, travel up to 3.40 mm, stop accepted, keyboard answered afterwards, no USB drop.
  So the 61-key bitmap is fine; the first reset came from the missing heartbeat/draining.
  The same capture showed the status byte for a feature flag flip once (Windows-key lock?); check that
  Gert's Windows key works, Fn+Win may toggle it.
- **Advanced keys `0x22` (decoded from the vendor JS 2026-11-24):** 40 slots. Read `22 80` gives one page
  per slot (page = slot, `[5]` = type, 0 empty). Write: one packet per slot `[0x22, slot, 0, 0, 0x32, type, ..]`,
  **no reply** (read back), all 40 written in a go. Types: 1 DKS, 2 MT, 3 TGL, 4 RS, 5 RKRT, 6 MDS (the vendor
  UI offers only DKS/MT/TGL/SOCD). Key actions are the key map's four wire bytes. MT: `[6..10]` hold,
  `[10..14]` tap, `[14]` hold time. TGL: `[6..10]` key. DKS: `[6..10]` four travel points, then four times
  (key 4 bytes + 4 stage values) from `[10]`; stage cell values 0..3 (0 none, 1 single press, 2 hold runs,
  3 end of a hold, from the vendor grid parser, unproven). A key uses a slot via key-map entry
  `[0x17, slot, slot, 0]`. Not yet in the settings backup file (profile.rs).
- **Per-key colours `0x09` (2026-11-24):** read `[1]=0x80|layer`, 8 pages × 18 RGB (slot order),
  write `[1]=layer` (acked `[09, layer]`), active layer `[1]=0x20` → reply `[1]`. Both layers were
  all black. **A colour write is not a no-op**: writing a layer makes it the active layer
  (confirmed: writing layer 0 switched active 1 → 0) and, per the first test, switches the
  lighting to the Custom effect (mode 10) with Custom's *own stored* brightness/direction (it had
  brightness 0, so the backlight went dark). The firmware keeps settings per effect. So the app
  always sends the lighting config right after any colour save. After the incident the lighting
  was restored with `fizz-probe --apply-light 2 4 4 FF0000 000000 2 1` (Gert agreed) and verified;
  that was also the first real lighting write and it read back exactly.
- **One-key retry (2026-11-24, agreed with Gert):** Esc only, 3 s, keys idle. The keyboard acked the
  start (`21 00 00 00 01 00`), sent no travel reports, accepted stop, kept answering, and Windows
  logged no removal. So a single-key test is stable *while idle*; the first run's reset came either
  from the full bitmap or from the report stream itself.
- **One-key test with presses (2026-11-24):** Right Ctrl (slot 122), 20 s, Gert pressing it:
  416 reports, travel 0..340 steps (= the full 0–3.40 mm), stop accepted, no USB removal. Reports
  are `21 00 00 00 03|05 01 row col lo hi …`, at a high rate while the key moves. So the stream
  itself is fine; the first reset most likely came from the **61-key bitmap**. (An earlier attempt
  with Esc was aborted because Esc interrupts Claude, see memory; still no disconnect.)
  `fizz-probe --travel-stop` sends only the stop, for cleanup after an interrupted test.
- Vendor app sources: `https://www.illumipc.com/app.js` (`WMJ1` + XOR `witmod-app-0x5a`);
  configs under `/config/` (`WMX1:` base64 XOR `witmod-config-0x5a`). Layout file for this board:
  `config/keys/7153USHEXYXACPARGB.json`.
- Finding things in the decoded JS: every command packet is built with `new Uint8Array(0x3f)`;
  the input dispatcher is the class with `["handle"](…)` and `switch(aFN){case 0x1:…`; command
  constants are a `const adw=0x1,adx=0x2,…` line. Names change between vendor builds.

## Status

| Feature | State |
|---|---|
| Device overview (name, firmware, build date, product code, serial, poll rate, calibration, features) | Done, read |
| Key lighting (effect, brightness, speed, rainbow, colours, direction) | Done. Read and write verified (probe `--apply-light`, 2026-11-24); the GUI's Apply not yet tried by Gert. Animated preview of all 14 effects since 2026-12-17; not yet compared side by side with the real keyboard |
| Key mapping, default + Fn layers | Done. Read verified; write path verified with a no-op write. A real remap via the GUI's Save button not yet tried |
| Actuation + rapid trigger (per key, multi-select) | Done. Read verified; write path verified with a no-op write. A real change via the GUI not yet tried |
| Polling rate (1/2/4/8 kHz on Overview, applies immediately) | Done. No-op write verified; a real change via the GUI not yet tried |
| Per-key colours (Custom effect: paint keys on the Lighting page) | Done. Read verified; colour write verified (acks + read-back); lighting write verified via probe. Painting from the GUI not yet tried |
| Macros: 10 slots, play modes, key/mouse steps with delays; assign via Key mapping | Done. Read verified; save path verified with the vendor-style all-slots write (test macro in, cleared again). Recording keys by typing is done and was tested with real key presses (letters, Shift+A, Ctrl+C, Space, F5, Tab, Enter, arrows; held key + focus loss). Saving a real macro via the GUI and assigning it not yet tried |
| Snap tap (SOCD): on/off, up to 20 pairs with 4 modes | Done. Read verified; no-op writes verified; a real change via the GUI not yet tried |
| Backup and restore of all settings (Settings page; 9 sections) | Done. Probe round trip passed (everything written back, read again, identical). Save and Restore clicked in the real app: restored, the safety backup written first, keyboard identical afterwards |
| Calibration (guided, all keys) | Done. **Run for real by Gert 2026-11-24**: all 61 keys reported done in 28 s, the keyboard announced Finished by itself, Stop was accepted, settings identical before/after (profile compare), still reports calibrated. Calibration data can't be read or backed up, so nothing is undoable except calibrating again |
| Live travel test (Key test page: one-key depth readout, actuation marker, keyboard drawing) | Done. **Probe session with all 61 keys passed, and Gert used the app's Key test page on the real keyboard 2026-11-24: works well** (see Protocol essentials). Page and worker session checked with a simulated run (`FIZZ_KEYTEST_DEMO=1`, both themes). The start packet is still on the blocked list; only `Keyboard::start_travel_test` bypasses it. |
| Advanced keys (tap/hold MT, toggle TGL; DKS shown and kept, not editable) | Built 2026-11-24. Protocol decoded from the vendor JS; `--read-advanced` and a no-op `--rewrite-advanced` (all 40 slots) verified on the real keyboard (all slots empty). **Real tap/hold saved from the GUI by Gert 2026-12-08 (Caps: tap Esc, hold L-Ctrl): works.** Toggle not yet tried. Hold-time unit (raw byte, vendor slider 150-250 step 10, assumed ms) and DKS step/travel semantics are unproven |
| Packet log | Done |
| Theme setting (System/Dark/Light, persisted) | Done |
| Hot-plug reconnect / unplug detection | Built; unplug detection untested |
| Linux | Builds and runs (Wayland/KDE, 2026-12-17, with the simulated keyboard). The udev rule works: installed on Gert's PC 2026-12-17, the user can open all three hidraw interfaces. The AppImage connected and read everything from the real keyboard the same day; writing from Linux is still untested |

## Roadmap (in order)

1. ~~Actuation and rapid trigger~~ done 2026-11-24. Follow-ups, in order:
   - **Live travel test** (Gert, 2026-11-24: in the vendor app it shows only the key being pressed and
     its depth, one key at a time, jumping between keys; the vendor code nevertheless requests all keys
     in the bitmap, same as our first attempt, so the vendor must do something we don't (heartbeat `0x01`
     during the test? reading fast? a different order) or our reset had another cause. UI should be a
     single "key being pressed" readout. Alternative to investigate: the `0x23` ADC stream.)
     Blocked after a 61-key start reset the keyboard. One key is stable,
     including while pressed (0–340 steps). Next, each with Gert's OK and a non-Esc key: a small
     bitmap (e.g. 5 keys), then larger ones, to find what's safe; maybe the vendor's `0x01`
     heartbeat matters for the full set. If only small sets are safe, the UI can test the
     selected keys only. The worker must stream input (no `drain()`/heartbeat while testing) and
     always send `[5]=3` on stop, page change and shutdown. If it works: show a live
     bar per key on the drawing.
   - ~~Calibration~~ done 2026-11-24: built and run for real with Gert (see Status and Protocol
     essentials). Rule stays: never start a calibration without Gert at the keyboard.
   - Reset to defaults `[5]=6` (unknown defaults; ask first). Presets/quick buttons (e.g. "Gaming 0.4 mm").
2. ~~Polling rate setting~~ done 2026-11-24.
3. ~~Per-key RGB~~ done 2026-11-24 (edits the active colour layer only). Possible follow-ups:
   switch between the two colour layers (writing a layer activates it), drag-to-paint, presets.
4. ~~SOCD~~ done 2026-11-24 (not originally on the list; found by the survey).
5. ~~Macros~~ done 2026-11-24 (editor; save writes all 10 slots). ~~Recording~~ done 2026-11-24:
   "Record keys" appends typed keys to the steps (Recorded pauses or Fixed delay), captures
   left/right modifiers, stops on Stop / other slot / other page / losing window focus / 40 steps,
   and releases keys still held. Limits: Windows key and keys the OS grabs can't be recorded
   (use Add key press); mouse clicks aren't recorded (use Add click); Ctrl+Insert, Shift+Insert and
   Shift+Delete are recorded as C, V and X; numpad digits as top-row digits. Possible follow-ups:
   edit the key of an existing step, record mouse clicks, drag to reorder.
   Original notes: `0x19`: read slot `[1]=0x80+slot`, write `[1]=slot` 58-byte pages (256-byte buffer),
   delete `[1]=3 [4]=index`. Step = `{keyCode, type|state<<4, delayHi, delayLo}`. Key-map kind `0x10`
   with `arg1` = macro index. Needs a recorder UI.
6. ~~Export/import of all settings~~ done 2026-11-24 (Settings page; also restores files made by
   the probe's `--profile-export`). Possible follow-ups: import from any path with a file dialog,
   delete saved files, restore only chosen sections. Dead zones dropped (Gert doesn't remember them in
   the vendor app and the status flag is off); advanced keys: Gert's screenshot of the vendor app's Advanced Keys page (2026-11-24) shows it
   offers only Dynamic Key Stroke (DKS, 1-4 functions at 4 press depths), Tap/Hold (MT), Toggle (TGL)
   and SOCD, so rapid snap, RKRT, MDS and dead zones don't exist for this keyboard. DKS, MT and TGL are
   possible later features (read `0x22 80`, 40 slots, all empty now; the keyboard's status flags for
   them are off, so prove with a read-only test first). The vendor sidebar: Key Settings, Advanced
   Keys, Light Settings, Trigger Settings, Switch Calibration, Other Settings, Theme Settings,
   Profile Settings (a "Default Profile", probably stored in the browser), Factory Reset (not built). Skip: profiles (no
   reply), locks (flag off), switch types (one type), sleep timer (blocked command).
7. Release: **1.0 released 2026-12-08** (tag `v1.0.0`). `.github/workflows/release.yml` builds Windows + Linux on GitHub when a release is published (or by hand with a tag) and uploads the zip/exe/tar.gz. App icon added 2026-12-17 (after 1.0; the Windows exe icon is untested until the next Windows build). Still to do: try saving settings to the real keyboard from Linux.

## Ideas / open questions
- What do light-config `power` and `timer` bytes mean? Passed through unchanged for now. The vendor preview
  goes dark when `power` is not 0 (so 1 probably means lights off); unproven on the keyboard.
- Does `0x14 02` mean factory reset or sleep-timer read on this firmware? Keep blocked until proven.
- Fn layer "built-in actions": which Fn combos does the firmware provide (Fn+1..= → F1..F12?)? Could
  be listed in the UI once known (observe with the packet log / key tester).

## Gert's preferences
- Rust, cross-platform (Windows first, Linux next). This app uses the dark neumorphic style (since 2026-12-17).
- Wants the real keyboard tested where safe; ask before behaviour-changing writes.
- Keep this file current: record decisions, findings and roadmap changes here.
