# Object style

How stock objects look. It was written from style lab samples the maintainer approved, and tested by
building objects from it alone, each from a brief saying what kind of thing to make. Build a stock
object, or restyle an old one, to this. Structures follow [docs/structures.md](../docs/structures.md).

## The look

Plain and painted-looking: chunky, hand-made, warm and bright. No image is painted for one object alone.
The detail a painter would add goes into pieces in their own colours, or into a few shared tiling
materials. Seen from a distance, an object reads by its outline and its few big colours. Up close, its
edges, bands and boards make it look made by hand.

## Proportions

- **Overall size about real, a little generous (1.1 to 1.2 times).** A barrel 3.2 ft tall, a crate 2.6
  ft, a table top 2.7 ft up, a lamp post 10.4 ft, a fence 4 ft. Solid bodies (an anvil, a pot, a cart's
  tub) are this size; only members get thicker.
- **Members thick: 1.5 to 2 times real.** Posts 0.6 to 1 ft square, rails 0.5 ft across, planks 0.3 to
  0.4 ft thick, a barrel 2.3 ft across. Going further (another 1.5 times) looks like a toy. Save that for
  soft or stuffed things (a dummy, a sack).
- **Squat and heavy.** Things sit low and broad. Furniture too: a chair is a low, wide box with a
  short solid back, not a tall upright one. A base is wider than what it carries, often stepped
  in two tiers. A box on a stand sits on a short thick post or a block, not a tall thin one. When in
  doubt, make it lower and wider. A stone craftsman's piece (a forge, a fountain, a plinth) gets a
  lighter coping, a stepped base and its metal on its edges.
- **Few, big parts.** Name the 3 to 6 parts that make the silhouette, and make them first. Detail comes
  after, and never thins the outline.
- **No piece thinner than 0.1 ft.** Iron bars and straps are 0.1 to 0.16 ft.

## Hand-made, not machined

- **Lean and wobble:** posts lean 1 to 3°, boards sag, rails waver. Use a steady seeded wobble, so a
  copy looks the same each time. Never use random numbers at build time.
- **Cut ends:** post tops are slanted or pointed (`wedge`, `pyramid`), not flat. Caps are stacked a
  little wider than what they sit on.
- **Uneven runs:** boards and blocks vary in width by about 20%, and joints move between courses.
- **Crooked long things are tubes:** rails, poles, ropes, lashings, stalks and branches are swept
  through wavering points (a `tubes` piece). Use `sides: 8` for round poles. Use `sides: 4` with an
  `aspect` for a plank or a board on edge.
- **Rustic or made by a craftsman.** The build brief says which when it matters; otherwise judge by
  where it stands. Farm, camp and wild things are rustic: log frames, lashed joints,
  pegs and crossed poles. A town's fixtures and furniture (a mailbox, a lamp post, a sign, a fountain,
  a bank's chest) and fine work (a shrine, a noble's chest) are made by craftsmen: square, symmetrical
  and heavy, on stepped bases, with metal trim on their corners and edges. Their wood is framed in a
  carved or painted border board of a second colour. Add an emblem or banner only when the brief asks
  for one.
- **What leans:** things raised by hand outdoors (posts, fences, stands, poles, stacks) lean and waver.
  Joined boxes (a chest, a cart's tub, a crate) stay square, but their boards vary in width and tone,
  and a lid or a plank may sit a little askew. Cast and forged things (an anvil, a pot) stay true.

## Low-poly

- Round pieces are 8-sided. Spheres keep their facets. The renderer draws them that way.
- Don't smooth or bevel. The flat faces are what the edges look outlines.

## Detail in pieces

What would be painted on is a piece of its own, a shade darker or lighter than what it sits on:

- A frame board along every edge of a crate, a door or a chest.
- Hoops and bands: on a barrel, broad `worn iron` or `bronze` hoops near its ends.
- Metal fittings: see Metal below.
- Patches sewn on cloth, a collar where an arm crosses a post, a rim round a lid.
- A thing's contents, shown: coals in a brazier, a meal on a table, a sword in a rack.

Keep to about 32 pieces. Spend them on the outline first and the trim second. A small part earns its pieces when it
says what the thing is for (a hammer on an anvil, arrows in a target, oars in a boat). Otherwise, if
it wouldn't show at 30 ft, leave it out.

## Metal

- **Two kinds of metal.** Fittings and forged things are pale and bright: worn steel with highlights.
  Wrought ironwork that stands on its own (a street lamp's post, a lantern's frame, a bracket, a
  railing) is dark `iron`, with `worn iron` only on its caps and edges.
- **Fittings are pale,** Fittings on wood are `worn iron`
  or `steel`, so they stand out light against it. Dark `iron` is only for small marks: nail heads,
  hinges' pins, a lock's keyhole.
- **Fittings are big.** A band's width (across the band, not along it) is a fifth to a third of the
  height of the face it crosses. Round a barrel, a keg or a beam, a band is a tenth to a sixth of its
  length. Corners get caps that wrap round them, a little wider than the band.
  A chest can be half metal, but a painted body keeps most of its paint showing.
- **Forged things** (an anvil, a blade, a tool's head) are `steel` or `worn iron` all over, a lighter top
  face on a slightly darker body. Fitted metal (wheels' tires and hubs, bands, hinges) is `worn iron`.
  Only cast pots, kettles and stoves are dark: `rusty iron`, with rims and lugs in `worn iron`.

## Shared materials

A big flat face or a big cylinder may wear a shared tiling material, tinted by its colour:

| material | for |
| --- | --- |
| grain | posts and beams, running along them |
| across | boards and arms lying across |
| boards | a face of upright boards: crate sides, walls, table ends |
| planks | table tops and floors (stock `planks`) |
| blocks | dressed stone (`stone` for rubble) |
| rock | natural rock: boulders, outcrops, standing stones |
| burlap | sacks, stuffed cloth and rough clothes |
| thatch | roofs, and straw in bulk: bales, a straw target butt (stock) |
| shingles | roofs (stock) |

- Grain runs the long way of the piece. A tube set's tile runs along each tube, so planks and poles
  swept as tubes wear `grain`.
- Don't put a material on small pieces or on spheres. It's noise there.
- Materials and edged pieces work together. When a face is already boards in pieces, don't give it the
  `boards` material too.
- Objects wear materials: where a material stands in for pieces (boards, courses of blocks), leave
  those pieces out and let the material carry them.
- Each is a tiled image in stock-objects, worn as a piece's `tile`
  (`{"image": "bigrain0", "every": 2.5, "jitter": 0.15}`: feet a copy covers, and how much each copy's
  shade varies): grain `bigrain0`, across `biacros0`, boards `biboard0`, planks `biplank0`, blocks
  `biblock0`, stone `bistone0`, rock `birock00`, burlap `biburlp0`, thatch `bithtch0`, shingles
  `bishngl0`, and also bricks `bibrick0` and cobbles `bicobbl0`.
- Slabs and structure themes wear the same images, as a surface's `tile` over its `color`
  (`{"color": "#7c8794", "tile": {"image": "biblock0", "every": 4, "jitter": 0.12}}`), so buildings
  match the objects round them.

## Colour

Warm and saturated, light more than dark. Wood is honey to orange, never dark brown. Vary the wood by
what it is: barrels, kegs, boats and furniture lean red-brown (`red wood`); posts, fences and planks left
out for years lean grey (`weathered wood`); new work is honey. Firewood is `bark` with `pale wood` cut
ends, never orange. A piece's
colour is its lit colour: shading darkens it, so pick it lighter than it looks in shade.

| name | hex | for |
| --- | --- | --- |
| wood | `#b8742f` | most wood |
| light wood | `#d88a36` | new or worked wood, rails, lids |
| pale wood | `#c9ad78` | weathered posts and fences |
| weathered wood | `#b49a68` | old boards |
| red wood | `#9a4a1e` | painted or stained wood, furniture |
| dark wood | `#6b4220` | frames, feet and trim against lighter wood only |
| iron | `#4a4648` | small dark marks only: nail heads, pins, keyholes |
| rusty iron | `#5a4438` | cast pots, kettles and stoves |
| worn iron | `#aaa49c` | bands, straps, corner caps, an anvil's body, tools' heads |
| steel | `#b8bcc4` | blades, an anvil's face, bright fittings |
| bronze | `#b07a30` | fine metal, braziers, bells |
| stone | `#7c8794` | dressed stone (blue-grey, not brown) |
| light stone | `#8e98a2` | copings, caps, alternate blocks |
| canvas | `#dcb474` | tents, awnings, covers |
| straw | `#b8963c` | straw, hay (not brighter: it oversaturates) |
| cloth | `#ddd6ae` | sacks, plain cloth |
| blue | `#3a5aa8` | a town's colour, heraldic cloth or paint |
| gold | `#d8a830` | a town's trim and emblems |
| red paint | `#a83228` | an accent paint |
| rope | `#c8a860` | rope and lashings |
| leather | `#8a5530` | bellows, straps, saddles, hides |
| bark | `#7a5430` | log bark; the cut ends are pale wood |
| ore | `#6e6258` | rock and ore in a cart or heap, with a few lumps of an accent |
| coals | `#d8461a` | hot coals and embers, glowing by themselves so they read as hot even by day |
| glow | `#ffe070` | what glows: a lantern's pane, hot coals' top |
| water | `#24414f` | water in a bucket, a trough, a well |
| brew | `#5a8a3a` | something boiling or strange in a pot |
| clay | `#b0603a` | pots, jars, tiles (rims a shade lighter) |
| roof red | `#9a3e26` | painted or tiled roofs, shingles |
| gourd | `#d8862a` | pumpkins, gourds, oranges |
| food | `#c88a48` | bread, grain, cheese |
| patch | `#a07a48` | patches on cloth, a shade off the cloth |
| stitching | `#2a2a36` | stitches, eyes, nail heads, a slot or hole: tiny dark marks only |
| limestone | `#a89c88` | cave formations: stalactites, stalagmites, flowstone |
| wet stone | `#d8ccb0` | a formation's wet tips and rims |
| rock | `#7a828c` | natural rock: boulders, rubble, a cave's roof |
| fabric | `#b04a38` | blankets, cushions, upholstery, rugs |
| fur | `#a08060` | hides and fur rugs (patches in `leather`) |
| glass | `#bcd0d8` | mirrors, panes, bottles |
| clear water | `#7fa8b8` | water in a bath or a basin, seen up close |
| ash | `#9a948c` | ash in a cold hearth |
| bone | `#e0d8c0` | bones, skulls, ribs |
| antler | `#cdb894` | antlers, horns, tusks, teeth |
| silk | `#dcd8cc` | webs and cocoons (strands in `cloth`) |
| char | `#4a3c32` | burnt timber, its broken ends in `wood` |
| blood | `#7a2222` | blood on the ground |
| meat | `#b05a48` | raw meat on a carcass |
| shell | `#e2d8b8` | eggs |
| sac | `#bcc48e` | egg sacs and other soft creature growths |
| fish | `#9aa8b0` | fish |
| violet | `#9a5ab8` | flowers and potions in purple |
| berry | `#b02448` | berries and fruit fillings |
| copper | `#c07a48` | copper stills and pots |
| brick | `#b0684a` | fired brick in ovens and flues |
| slate | `#4e545c` | slate boards and roofs |
| marble | `#dcd6c8` | temple columns, statues and fine tombs |
| moss | `#6a7e34` | moss on old stone |
| plum | `#7a2e52` | temple banners, mats and cushions |
| teal | `#3e6a5c` | painted picture frames, sea glass |
| coral | `#d4846e` | shell lips and the pink of shells |

- **Three to five colours an object,** not counting stock fire's own, glow, or tiny dark marks
  (`stitching`, `iron`). Each piece takes one. A busy working thing (a forge, a cart with its load) may
  go to six.
- **An accent only when the real thing has one.** Town fixtures carry the town's colours, and a painted
  sign or a banner has its paint. Working things (boats, carts, tools, scarecrows, woodpiles) stay in
  their materials' own colours: many browns, straws and metals, no paint added for interest.
- **No big dark surfaces.** Anything bigger than a hand is no darker than `rusty iron` or `dark wood`,
  and those only when the thing really is dark. A dark thing (a pot, bark, ore) still gets a lighter
  rim, cut face or top, so it reads at sunset. Darkest colours are for trim and marks.
- **Value contrast between neighbors:** light boards in dark frames, dark iron on honey wood. Two
  touching pieces in the same colour merge at a distance.
- **The first three colours are parameters,** so a placement can recolour them. Pick the three a
  builder would most want to change, in order: the body (a painted body's paint, or its main
  material), then its second material or trim, then the accent, or a second material when there's no
  accent. Tiny marks, glow and fire never take a parameter slot. Palette order is the order of first
  use, so make a body piece first.
- Hanging and wall things: the wall is at x = 0, the thing reaches out along +x, as the stock sign
  does. Brackets are pieces; chains are tubes.
- Things that glow use `glow` and a light. Fire is the stock flames, never a cone: flowing surfaces of
  the `flame` surface, tubes of tongues that flicker each on its own, as the `fires` collection has
  them, brighter where they rise out of something glowing. Its light is `#ff9a40`, flickering. A
  candle or lantern burns a few small tongues at each wick, and a lantern's glass is thin bars or
  windows cut through it, so its flame shows. A lantern's light is `#ffcf7a`, flickering, at night
  only.

## Looks the renderer adds

The renderer draws every object with three looks (`passes/objects.wgsl` and `objects/primitives.rs` in
`wanderdelve-render`), so build for them:

- **facet:** round pieces 8-sided.
- **shade:** sides lighter toward their head, as if lit from above.
- **edges:** each flat face gets a dark line round its edge and a lighter band inside it. This is why
  detail goes in boxes: every box gets painted edges for free.

Slabs and structures get the shade and edges too (`passes/slabs.wgsl`). A structure's edges are its
planes': a wall's ends, foot and head, a roof's rims and each piece of trim, not where a wall was cut
round its openings.

## Making one

Stock objects are built by `tools/stock-objects`, a recipe module a collection, with its kit
(`kit.rs`): the colours above by name (`Paint`), the shared materials (`Material`, worn with
`wearing`), pieces that name their paints, `tubes` for crooked long things, `wob`, `wavering` and
`lashing` for hand-made unevenness, and `set` for variants seeded by their names. An object's
palette is its paints in order of first use. Unpack the newest stock-objects release, then

    cargo run -p wanderdelve-edit --bin stock-objects -- <folder> <collection>

replaces each of the collection's objects that has a recipe, by name, keeping its id, and lists the
ones still left in their old look.

1. Say in a line what it is, how it was made, and what it's made of.
2. Name its silhouette parts and their sizes in feet, at the proportions above.
3. Say whether it's rustic or a craftsman's. Pick 3 to 5 colours from the table, and an accent only
   if the real thing has one.
4. Build the outline, then the trim. Make it crooked where it was made by hand.

## Checking one

Draw it with `delvedit picture`, beside a person (`--person`), close and from afar (`--far`), at
midday and at sunset (`--time sunset`), at night too if it shines (`--time night`), and beside its
reference (`--ref`) when there is one. Where the camera hides
what matters (inside a boat or a pot), draw it again from higher (`--tilt`). A hole (`cut`) carves
every piece it overlaps, its cut faces taking the hole's colour: that's how a pot shows its contents.
Check:

- Does the outline say what it is at 40 ft?
- Are neighboring pieces distinct?
- Is it chunky but not a toy? Is it low and broad enough?
- Is its metal pale and big enough to read?
- Is anything machined that should be hand-made?
- Is any big surface near black at sunset?

To review a collection, draw its sheets:

    delvedit sheet <folder> <collection> --before <last release, unpacked> --refs <folder> --person --out sheets/<collection>.jpg

Each object gets a row: its reference, how it looked before, and how it looks now at midday and at
sunset. A reference is `<object id>.png` or `.jpg` in the refs folder.
