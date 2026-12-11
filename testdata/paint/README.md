# Paint

`tile.json` is one tile's paint, from the testbed world's verdant continent, with one blend map
added: its 64 chunks, each with its looks, its points' weights and its patches, and its cells'
blend maps by index. `expected.json` is what the old client's `readPaint` made of that tile, some
cells' colours from afar by its `paintedColors`, and what `paintTextures` gives the shader to draw
it near. Both were made from the tile's lines in the old plate format, which nothing reads now, so
they stay as they are.
