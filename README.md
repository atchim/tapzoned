# 👆 tapzoned

Turn a single-finger touchpad tap into a left, right, or middle click chosen
by _where_ the finger lands — the way libinput's `button_areas` works for a
physical clickpad press, but on a tap, with no press at all.

## 🧠 How it works

`tapzoned` opens the touchpad's evdev node **read-only** and never grabs it,
so libinput keeps owning pointer motion and two-finger scroll. It watches for
a single-finger tap — a contact that lifts quickly without moving — reads
where it landed, and clicks the matching button:

- anywhere on the pad → **left**
- bottom-right corner → **right**
- small bottom-center patch → **middle**

Two-finger contacts are ignored, so libinput still handles scrolling.

Disable libinput's own (finger-count) tap-to-click so the two don't both
fire:

```sh
xinput set-prop "<your touchpad>" "libinput Tapping Enabled" 0
```

## 🖱️ Click backends

The click is delivered one of three ways, chosen automatically:

- **XTEST** when `DISPLAY` is set — the X11 way, what `xdotool` uses. No
  kernel module, no extra device. The default on a normal X session.
- **uinput** when there is no display — a virtual mouse via `/dev/uinput`.
  Works under Wayland too, but needs the `uinput` kernel module
  (`CONFIG_INPUT_UINPUT`) and the udev rule below.
- **dry run** with `--dry-run` — logs `tap → right` instead of clicking.
  Needs no injection privileges; use it to check detection and zones.

## 📦 Install

Gentoo, via the [eslop](https://github.com/atchim/eslop) overlay:

```sh
emerge x11-misc/tapzoned
```

From source:

```sh
cargo build --release
install -Dm755 target/release/tapzoned ~/.local/bin/tapzoned
```

## 🔌 Permissions

Reading the touchpad always needs membership in the `input` group:

```sh
sudo gpasswd -a "$USER" input   # then log out and back in
```

That alone is enough for the XTEST and dry-run backends. The **uinput**
backend additionally needs

- the `uinput` kernel module (`CONFIG_INPUT_UINPUT=m`), and
- a udev rule granting the `input` group access to `/dev/uinput` — shipped as
  [`udev/99-tapzoned.rules`](udev/99-tapzoned.rules); the ebuild installs it.

## ⚙️ Configuration

Optional. Copy [`tapzoned.example.toml`](tapzoned.example.toml) to
`~/.config/tapzoned/config.toml` and tune the tap window and zone sizes; any
omitted key keeps its default.

## 🛠️ Development

This repo uses [pre-commit](https://pre-commit.com). After cloning:

```sh
pre-commit install --install-hooks
```

The hooks run `cargo fmt` and `cargo clippy -- -D warnings`, format TOML and
Markdown, and apply a hygiene battery (trailing whitespace, end-of-file fixes,
merge-conflict and secret scanning) on commit; the commit message is checked
against Conventional Commits.

## 📄 License

[MIT](LICENSE).
