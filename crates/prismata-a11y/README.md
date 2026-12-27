# prismata-a11y

What Prismata tells assistive technology: what each thing on the screen is, what it is
called, the state it is in and what can be done with it. Part of
[Prismata Rust](https://github.com/boomerbowser/prismata-rust). In development.

- **`Is`** is what a thing is, as a person who hears it needs to know. Each is of one of
  the twelve roles of Prismata's component model.
- **`Says`** is what a component says of itself.
- **`Reader`** keeps what was told last, and tells only what differs.

It uses [AccessKit](https://github.com/AccessKit/accesskit)'s nodes, and holds no
system's own code.

Licensed under either of MIT or Apache-2.0, at your option.
