# rustylab

A Rust library that reads and edits FontLab files.

It opens a FontLab JSON file (`.vfj`), as FontLab 8 writes it, and tells you what the font holds. When you change something, it replaces only the values you changed. Every other byte of the file stays as it is.

```rust,no_run
use rustylab::{Spacing, Vfj};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut file = Vfj::parse(&std::fs::read_to_string("MyFont.vfj")?)?;

    let font = file.font()?;
    for master in &font.masters {
        println!("{}: {} kerning pairs", master.name, master.kerning.pairs.len());
    }

    // Give the A of the first master 10 more units on its left.
    let master = &font.masters[0];
    let layer = master.name.clone();
    file.space(&[Spacing { glyph: "A".into(), layer, left: 10.0, right: 0.0 }])?;

    // Kern A and V.
    let mut kerning = master.kerning.clone();
    kerning.pairs.insert(("A".into(), "V".into()), -80.0);
    file.set_kerning(&master.name, &kerning)?;

    std::fs::write("MyFont-edited.vfj", file.text())?;
    Ok(())
}
```

## What it covers

| | Read | Edit |
|---|---|---|
| Masters and axes | yes | |
| Outlines, components and anchors | yes | they move with the sidebearings |
| Sidebearings and advance widths | advance widths | yes |
| Kerning groups and pairs | yes | yes |
| Feature code and glyph classes | yes | |

It does not read `.vfc`, FontLab's binary format, yet. In FontLab, **File > Export Font As > FontLab JSON** turns a `.vfc` into a `.vfj`.

When the library meets something it cannot change without guessing, it returns an error and leaves the file as it was.

FontLab builds some glyphs itself, such as many accented letters, and may replace their new sidebearings when it opens the file. `Layer::is_automatic` and `Layer::has_linked_metrics` tell you which layers this can happen to.

## Licence

MIT or Apache 2.0, as you prefer.

Lineto makes this library. It is not affiliated with FontLab.
