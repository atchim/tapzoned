# 👆 tapzoned

Turn a single-finger touchpad tap into a left, right, or middle click chosen
by _where_ the finger lands — the way libinput's `button_areas` works for a
physical clickpad press, but on a tap, with no press at all.

## 🧠 How it works

`tapzoned` opens the touchpad's evdev node **read-only** and never grabs it,
so libinput keeps owning pointer motion and two-finger scroll. It watches for
a single-finger tap — a contact that lifts quickly without moving — reads
where it landed, and injects the matching button through a uinput virtual
pointer:

- anywhere on the pad → **left**
- bottom-right corner → **right**
- small bottom-center patch → **middle**

Disable libinput's own (finger-count) tap-to-click so the two don't both
fire:

    xinput set-prop "<your touchpad>" "libinput Tapping Enabled" 0

Two-finger contacts are ignored, so libinput still handles scrolling.

## 📦 Install

Gentoo, via the [eslop](https://github.com/atchim/eslop) overlay:

    emerge x11-misc/tapzoned

From source:

    cargo build --release
    install -Dm755 target/release/tapzoned ~/.local/bin/tapzoned

## 🔌 Permissions

`tapzoned` reads `/dev/input/event*` and writes `/dev/uinput`, so it needs

- membership in the `input` group, and
- a udev rule granting that group access to `/dev/uinput` — shipped as
  [`udev/99-tapzoned.rules`](udev/99-tapzoned.rules); the ebuild installs it.

## ⚙️ Configuration

Optional. Copy [`tapzoned.example.toml`](tapzoned.example.toml) to
`~/.config/tapzoned/config.toml` and tune the tap window and zone sizes; any
omitted key keeps its default.

## 📄 License

[MIT](LICENSE).
