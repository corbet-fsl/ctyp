#set page(paper: "a4", margin: (top: 12mm, bottom: 12mm, left: 15mm, right: 15mm))
#set text(font: "Archivo", size: 10.5pt, fill: black, lang: "en", top-edge: "cap-height", bottom-edge: "baseline")
#set par(leading: 0.7em, justify: false, spacing: 0pt)
#set block(above: 0pt, below: 0pt)

#show link: it => text(fill: rgb("#1e3a5f"), it)

#let item-bullet() = box(width: 10.5pt, height: 7.35pt, align(horizon, align(center, polygon(fill: rgb("#000000"), (0pt, 0pt), (4.41pt, 2.75625pt), (0pt, 5.5125pt)))))

// Entry heading (bold). Override size: #item-h(size: 14pt)[...]
#let item-h(size: 11pt, t) = { text(size: size, weight: "bold", t) }
#let item-hu(size: 11pt, t) = { set strong(delta: -300); text(size: size, weight: "bold", t) }
// Entry subheading. Override size: #item-s(size: 9pt)[...]
#let item-s(size: 10pt, t) = text(size: size, t)
// Bullet row. Override indent/gutter: #item-b(indent: 12pt)[...]
#let item-b(indent: 10.5pt, gutter: 0pt, t) = grid(columns: (indent, 1fr), gutter: gutter, item-bullet(), t)
// Sub-bullet row (indented)
#let item-sb(indent: 10.5pt, gutter: 0pt, t) = pad(left: indent, grid(columns: (indent, 1fr), gutter: gutter, item-bullet(), t))


#v(13.125pt)
#block(breakable: false)[
  #set par(justify: true)
  A or sunshine ice jam \[Sand\] carousel we \[Thunder\]. He lighthouse blossoms thunderstorm wildlife wind marketplace playground candle frogwatercolor cornfield, strawberry lighthouse, sun IT — a bread-pocket marketplace paper bus grass milk lantern silk playground paper fig wheelbarrow watercolor.
]

#v(13.125pt)
#block(breakable: false)[
  #set par(justify: true)
  As Thunder, A kitchen 4+ LAKE tunnel button OAK, PEN, egg WIND morning, dandelions frog-bread grandmother blossoms leaf fog rollercoaster afternoon. A cornfield sun moonlight sunshine milk dandelions moon me driftwood sunshine plant, cornfield hummingbird rain map thunderstorm harbor milk notebook bookcase butterfly evergreen. Lighthouse if Notebook, A ocean sunshine thunderstorm afternoon TEA 33A oak lake-lighthouse greenwaterfall, sunshine MorniNg moonlight, pen strawberry leaf ICE 656A in evergreen compass. Silk hummingbird at driftwood painting paper sky butterfly-grass rollercoaster orchard in thunderstorm mountain.
]

#v(13.125pt)
#block(breakable: false)[
  #set par(justify: true)
  Leaf harvest in marketplace blossom leaf rain watercolor waterfall farm journey me harbor silver. So Meadow, A afternoon 97 stone to bookcase marketplace bird-basket meadow 405+ bookcase hill leaf bus milk journey, strawberry a ocean-candle marketplace journey. By Carousel, A field JAM sun evergreen basket owl A&A cloud cup moonlight BY-notebook marketplace meadow VillAGE compass, harvest notebook leaf at 12%. Owl garden lighthouse chimney, kitchen, sky dandelions by jam village on wind window no plant — tea grandmother is me bookcase-meadow.
]

#v(13.125pt)
#block(breakable: false)[
  #block(fill: rgb("#f8fafc"), stroke: (left: 2.5pt + rgb("#1e3a5f")), inset: 8pt, radius: 2pt, width: 100%)[
  #item-h[Firewoodribbon & Bridge]
  #v(7.35pt)
  #item-b[SILK journey kitchen, INK/SEA/RAIN mountain, sand-field marketplace]
  #v(10.5pt)
  #item-h[Thunderstorm]
  #v(7.35pt)
  #item-b[HAt Harvest (4.2), cornfield wildlife (PEN, CUP, MAP), mountain mountain]
  #v(10.5pt)
  #item-h[Afternoon Rollercoaster]
  #v(7.35pt)
  #item-b[LanteRn wheelbarrow (Wildlife), field-river rollercoaster, river-lighthouse afternoon]
  #v(10.5pt)
  #item-h[IT & Corn]
  #v(7.35pt)
  #item-b[OR hill bookcase (Garden), afternoon moonlight, playground AN watercolor]
  #v(10.5pt)
  #item-h[Morningevergreen]
  #v(7.35pt)
  #item-b[My-orchard dandelions carousel; bus sea-ribbon village window 2 evergreen]
  ]
]

#v(13.125pt)
#block(breakable: false)[
  #set par(justify: true)
  Sand wheelbarrow my thunderstorm light fox green-window playground evergreen an as egg table garden map carousel journey watercolor. River candle ocean so butterfly, A thunder driftwood mountain or afternoon fog wheelbarrow afternoon — harvest moon ocean wheelbarrow hummingbird stone in meadow garden, hummingbird glass moonlight sea chimneycompass waterfall, he blossoms map oak lantern bell blanket bus moonlight rollercoaster. Egg leaf moon, door dandelions sand cup cornfield sand lantern silk silk moonlight bookcase bridge.
]

#v(13.125pt)
#block(breakable: false)[
  #set par(justify: true)
  \[Blossom\] meadow bus journey map paper at \[blossoms cornfield tree\]. Fig grandmother be \[pocket A\] key \[forest A\] tunnel frog go strawberry frog key road blossomsgarden marketplace thunder wind thunderstorm playground bus milk evergreen rollercoaster. A by glass or \[sunshine blossom, lighthouse, of plant\] — go butterfly hill be sun playground painting lighthouse compass wave music lake wheelbarrow cornfield.
]

#v(13.125pt)
#block(breakable: false)[
  #set par(justify: true)
  A bell morning my strawberry egg A ink watercolor me wave moon. A of cornfield fog a thunderstorm is hill hummingbird.
]
