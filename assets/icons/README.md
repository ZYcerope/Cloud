# Cloud icon system

Cloud 0.1.4 uses original SVG artwork designed for the product. The set is intentionally colorful but restrained: blue and cyan for storage, violet for code and media, amber for favorites and archives, and coral for PDF documents. Large surfaces remain white and neutral.

## File icons

- `folder.svg`: blue folder with a layered front face.
- `files.svg`: a stack of documents for unknown or generic files.
- `document.svg` and `pdf.svg`: text documents and PDF.
- `image.svg`, `video.svg` and `audio.svg`: media.
- `archive.svg`: compressed archives.
- `code.svg`: source and structured data.
- `spreadsheet.svg` and `presentation.svg`: office files.
- `cloud.svg`: the desktop product mark.

## Design rules

- SVG only; no raster icon dependencies and no network lookups.
- 32 by 32 view boxes for file symbols and 24 by 24 for compact navigation symbols.
- Category colors are applied inside each SVG, so they remain visible at small sizes.
- Keep the surrounding interface white, quiet and readable.
- Avoid green status decoration, neon colors, large gradients on surfaces and decorative icon containers.

## Typography

The desktop requests the **Inter** system font and falls back to the platform sans-serif if Inter is not installed.

- Upstream: https://github.com/rsms/inter
- License: SIL Open Font License 1.1.
