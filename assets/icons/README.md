# UI assets

## Lucide SVG icons

The bundled UI symbols are sourced from [Lucide](https://github.com/lucide-icons/lucide), an open-source SVG icon library.

- Upstream: https://github.com/lucide-icons/lucide
- License: ISC, with the upstream MIT notice for Feather-derived symbols.
- Required notices: see [THIRD_PARTY_LICENSE.txt](THIRD_PARTY_LICENSE.txt).

Cloud keeps the SVG paths local so desktop UI does not need a network connection to draw icons. Bundled symbols include cloud, files, folder, file-text, file-image, clock, star, search, upload, folder-plus, share-2 and lock-keyhole. Keep their stroke style consistent (24×24 viewBox, 2px stroke, rounded line caps/joins) when adding more symbols.

## Typography

The desktop requests the **Inter** system font and falls back to the platform sans-serif if Inter is not installed. The project does not bundle font binaries.

- Upstream: https://github.com/rsms/inter
- License: SIL Open Font License 1.1.
- Install Inter at the operating-system level to get the same typography on every device.
