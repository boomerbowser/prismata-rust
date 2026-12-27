# prismata-ui

Prismata's interface, from the view model up (design 01 §5 and §6). In development.

- **A view is a value.** The application describes its screen from its state, again after every change. The library compares the two descriptions and changes only what differs.
- **The tree persists.** Each element knows its parent, its children and what about it has changed: its layout, its paint, or what assistive technology reads.
- **The application's own code may panic.** `Guard` says whether that reaches the developer or is contained and reported.

- **What is seen is what is told.** A component says what it is (`says`), and its words and its state are read off the screen for who does not see it.
- **The words of a field are the application's.** `field` shows them, takes what a person types or composes, and says what they are.
