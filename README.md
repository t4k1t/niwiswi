# niwiswi

The **ni**ri **wi**ndow **swi**tcher.

## Themes

![Example 'stargruv' theme](examples/themes/stargruv.css)

![stargruv theme](demo/niwiswi-demo.gif)

Default GTK theme

![Default GTK theme](demo/niwiswi-demo-gtk-default-light.gif)

## Usage

```sh
niwiswi
```

For use with a dynamic menu or fuzzy finder like `dmenu` or `fuzzel`, run *niwiswi* with the `-l/--list` flag instead:

```sh
niwiswi -l
```

## Env

- `NIWISWI_MAX_CHARS`: Character limit to truncate app ID and title at.
- `NIWISWI_CSS`: Custom CSS file path.
- `NIWISWI_SEARCH_ON_START`: Open window search bar on start.
