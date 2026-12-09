# Fonts

Cinzel for headings and Inter for everything else, both under the SIL Open Font License 1.1 (the `*-OFL.txt` files beside them). Neither reserves a font name, so they can be cut down without renaming.

They come from the variable fonts in [google/fonts](https://github.com/google/fonts) (`ofl/cinzel/Cinzel[wght].ttf`, `ofl/inter/Inter[opsz,wght].ttf`), pinned to one weight each and cut down to Latin with [fontTools](https://github.com/fonttools/fonttools):

```sh
fonttools varLib.instancer 'Cinzel[wght].ttf' wght=700 -o cinzel-bold.ttf
fonttools varLib.instancer 'Inter[opsz,wght].ttf' wght=400 opsz=14 -o inter-regular.ttf
fonttools varLib.instancer 'Inter[opsz,wght].ttf' wght=600 opsz=14 -o inter-semibold.ttf
pyftsubset <font>.ttf --layout-features='kern,liga,calt' \
  --unicodes='U+0020-007E,U+00A0-00FF,U+0131,U+0152-0153,U+02C6,U+02DA,U+02DC,U+2013-2014,U+2018-201E,U+2022,U+2026,U+2030,U+2039-203A,U+20AC,U+2122,U+2190-2193,U+2212,U+00D7'
```

The app embeds them, so they ship inside the binary.
