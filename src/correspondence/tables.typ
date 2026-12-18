// The locale tables are the two JSON files in `tables/`: the Rust functions read the very same
// files, so there is one copy of each table. `letter.typ` imports both from here.
#let locales-table = json("tables/locales.json")
#let countries-table = json("tables/countries.json")
