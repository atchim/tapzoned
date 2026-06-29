# tapzoned Context

A touchpad daemon that turns the position of a single-finger tap into a
pointer button. Documents the shared vocabulary used by the source and its
config.

## Language

**Tap-zone click**:
A synthesized pointer button — left, right, or middle — chosen by where a
single-finger tap lands, not by how many fingers tap. The whole reason
`tapzoned` exists.
_Avoid_: tap-to-click (libinput's count-based feature), soft click

**Zone**:
A region of the pad whose taps map to one button. Three of them: the left
default (everywhere), the right corner (bottom-right), and the middle patch
(bottom-center).
_Avoid_: button area (reserved for libinput's physical-press feature), region

**Contact**:
One finger on the pad, from touch-down to lift. A **Tap-zone click** fires
only for a contact that is single-fingered, brief, and still.
_Avoid_: touch, press, gesture

**Passive read**:
Opening the touchpad evdev node without grabbing it, so libinput keeps
driving pointer motion and scroll while `tapzoned` only adds clicks.
_Avoid_: intercept, grab, hook

**Click backend**:
The mechanism that delivers a **Tap-zone click** to the system: XTEST
(through the X server), uinput (a virtual pointer device), or dry-run (logs
only, injects nothing).
_Avoid_: input backend (input is the **Passive read** side), output device,
udev (names only the uinput permission rule)
