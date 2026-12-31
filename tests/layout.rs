//! Where labelled elements and runs of text stand on the finished pages.

use ctyp::{
    CompileRequest, Element, Engine, Error, FontStyle, Layout, Limits, LinkTarget, PageBox, Rect,
    TextRun, fonts,
};

/// A page of 400 by 300 points with margins of 20: the text area is 360 by 260.
const PAGE: &str = "#set page(width: 400pt, height: 300pt, margin: 20pt)\n\
    #set text(font: \"Archivo\", size: 10pt, fallback: false)\n";

fn layout_of(body: &str) -> Layout {
    let engine = Engine::builder()
        .fonts(fonts::documents())
        .source("main.typ", format!("{PAGE}{body}"))
        .unwrap()
        .build()
        .unwrap();
    let output = engine.compile(CompileRequest::new("main.typ")).unwrap();
    engine.layout(&output.document).unwrap()
}

fn one<'a>(layout: &'a Layout, label: &'a str) -> &'a Element {
    let found: Vec<_> = layout.labelled(label).collect();
    assert_eq!(found.len(), 1, "<{label}>");
    found[0]
}

fn pages(element: &Element) -> Vec<usize> {
    element.boxes.iter().map(|at| at.page).collect()
}

fn only(element: &Element) -> Rect {
    assert_eq!(element.boxes.len(), 1, "<{}>", element.label);
    element.boxes[0].bounds
}

fn right(rect: Rect) -> f64 {
    rect.x_pt + rect.width_pt
}

fn bottom(rect: Rect) -> f64 {
    rect.y_pt + rect.height_pt
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn a_field_in_a_sentence_and_one_over_two_lines_have_their_own_boxes() {
    let layout = layout_of(
        "#par[The price is #[1 200 EUR] <price> for all of it.] <sentence>\n\n\
         #par[#lorem(12) #[#lorem(14)] <long> end.] <second>\n",
    );
    let sentence = only(one(&layout, "sentence"));
    let price = one(&layout, "price");
    assert_eq!(price.kind, "text");
    let price = only(price);
    assert!(price.width_pt > 30.0 && price.width_pt < 60.0, "{price:?}");
    assert!(price.x_pt > sentence.x_pt && right(price) < right(sentence));
    assert!(near(price.y_pt, sentence.y_pt) && near(price.height_pt, sentence.height_pt));

    // Over two lines: taller than one line, and from the left edge to beyond its start.
    let long = only(one(&layout, "long"));
    assert!(long.height_pt > 1.5 * price.height_pt, "{long:?}");
    assert!(near(long.x_pt, 20.0), "{long:?}");

    let words: String = layout.pages[0]
        .text
        .iter()
        .filter(|run| {
            run.inside
                .iter()
                .any(|&at| layout.elements[at].label == "price")
        })
        .map(|run| run.text.as_str())
        .collect();
    assert_eq!(words, "1 200 EUR");
}

#[test]
fn a_paragraph_over_two_pages_has_a_box_on_each_and_the_marginals_stay_out() {
    let layout = layout_of(
        "#set page(header: [#[Head] <h>], footer: [#[Foot] <f>])\n\
         #par[#lorem(100) with a note.#footnote[#[At the foot.] <note>] #lorem(200)] <p>\n",
    );
    let paragraph = one(&layout, "p");
    assert_eq!(pages(paragraph), [0, 1]);
    let [first, second] = [paragraph.boxes[0].bounds, paragraph.boxes[1].bounds];
    // Neither the running head above nor the foot, the rule and the note below belong to it.
    let head = only(layout.labelled("h").nth(1).unwrap());
    assert!(second.y_pt >= bottom(head), "{second:?} {head:?}");
    let note = only(one(&layout, "note"));
    // The rule stands about 5 points above the note, the last line a clearance above that.
    assert!(bottom(first) < note.y_pt - 8.0, "{first:?} {note:?}");
    assert!(bottom(note) <= 283.0, "{note:?}");
    // What a marginal labels is still found, as an element of its own on every page.
    let feet: Vec<_> = layout.labelled("f").map(pages).collect();
    assert_eq!(feet, [[0], [1]]);
}

#[test]
fn a_table_over_two_pages_and_its_broken_cell_are_followed() {
    let layout = layout_of(
        "#table(columns: (1fr, 1fr),\n\
           table.header[Item][Text],\n\
           ..range(10).map(i => ([Row #i], [short])).flatten(),\n\
           [#table.cell[Long] <left>], [#table.cell[#lorem(100)] <right>],\n\
         ) <t>\n",
    );
    let table = one(&layout, "t");
    assert_eq!(table.kind, "table");
    assert_eq!(pages(table), [0, 1]);
    let right_cell = one(&layout, "right");
    assert_eq!(right_cell.kind, "cell");
    assert_eq!(pages(right_cell), [0, 1]);
    for (cell, whole) in right_cell.boxes.iter().zip(&table.boxes) {
        assert!(cell.bounds.x_pt > 200.0, "{cell:?}");
        assert!(cell.bounds.y_pt >= whole.bounds.y_pt - 0.01);
        assert!(bottom(cell.bounds) <= bottom(whole.bounds) + 0.01);
    }
    // The neighbour ends on the first page and takes nothing from the long one.
    let left = only(one(&layout, "left"));
    assert!(right(left) < 200.0, "{left:?}");
}

#[test]
fn blocks_have_their_frame_and_a_float_is_no_part_of_the_text_around_it() {
    let layout = layout_of(
        "#block(height: 40pt, width: 100%) <empty>\n\
         #block(width: 200pt, inset: 5pt)[In a block] <held>\n\n\
         #par[#lorem(150)] <p>\n\
         #place(top, float: true)[#block(width: 100%, height: 30pt)[Floating] <float>]\n\
         #par[#lorem(200)] <q>\n",
    );
    let empty = only(one(&layout, "empty"));
    assert!(
        near(empty.height_pt, 40.0) && near(empty.width_pt, 360.0),
        "{empty:?}"
    );
    let held = only(one(&layout, "held"));
    assert!(near(held.width_pt, 200.0), "{held:?}");

    let float = one(&layout, "float");
    let float_page = float.boxes[0].page;
    let float = only(float);
    for label in ["p", "q"] {
        for at in &one(&layout, label).boxes {
            if at.page == float_page {
                assert!(
                    at.bounds.y_pt >= bottom(float),
                    "<{label}> {at:?} {float:?}"
                );
            }
        }
    }
}

#[test]
fn a_footnote_has_a_box_at_the_mark_and_one_at_the_foot() {
    let layout = layout_of("A claim.#footnote[The source.] <n>\n");
    let note = one(&layout, "n");
    assert_eq!(note.kind, "footnote");
    let [mark, foot]: [PageBox; 2] = note.boxes[..].try_into().unwrap();
    assert_eq!((mark.page, foot.page), (0, 0));
    assert!(
        mark.bounds.y_pt < 40.0 && foot.bounds.y_pt > 250.0,
        "{note:?}"
    );
}

#[test]
fn runs_name_their_face_and_the_letters_it_lacks() {
    let layout = layout_of(
        "Plain *bold* _slanted_ and two: 中文中 <x>\n\n#[same] <twice> #[name] <twice>\n",
    );
    let run = |text: &str| {
        layout.pages[0]
            .text
            .iter()
            .find(|run| run.text.contains(text))
            .unwrap()
    };
    assert_eq!(run("Plain").font_family, "Archivo");
    assert_eq!(run("Plain").font_weight, 400);
    assert_eq!(run("Plain").font_style, FontStyle::Normal);
    assert!((run("Plain").font_size_pt - 10.0).abs() < 1e-9);
    assert_eq!(run("bold").font_weight, 700);
    assert_eq!(run("slanted").font_style, FontStyle::Italic);
    assert_eq!(run("Plain").missing, Vec::<char>::new());
    let missing: Vec<char> = layout.pages[0]
        .text
        .iter()
        .flat_map(|run| run.missing.iter().copied())
        .collect();
    assert_eq!(missing, ['中', '文']);
    assert_eq!(layout.labelled("twice").count(), 2);
    assert!(near(layout.pages[0].width_pt, 400.0) && near(layout.pages[0].height_pt, 300.0));
}

#[test]
fn a_link_to_an_address_has_its_area_and_the_address() {
    let layout = layout_of("#par[Write to #link(\"mailto:ada@example.org\")[Ada] today.] <p>\n");
    let [link] = &layout.pages[0].links[..] else {
        panic!("{:?}", layout.pages[0].links);
    };
    assert_eq!(
        link.target,
        LinkTarget::Address("mailto:ada@example.org".to_owned())
    );
    let word = layout.pages[0]
        .text
        .iter()
        .find(|run| run.text == "Ada")
        .unwrap();
    assert!(
        near(link.bounds.x_pt, word.bounds.x_pt),
        "{link:?} {word:?}"
    );
    assert!(near(link.bounds.width_pt, word.bounds.width_pt));
    assert!(link.bounds.y_pt < bottom(word.bounds) && bottom(link.bounds) > word.bounds.y_pt);
}

#[test]
fn a_run_gives_its_baseline_on_the_page() {
    // Two sizes on one line stand on one baseline, although their boxes differ.
    let layout = layout_of("small #text(size: 20pt)[big]\n");
    let runs = &layout.pages[0].text;
    let (small, big) = (&runs[0], &runs[runs.len() - 1]);
    assert!(near(small.baseline_pt, big.baseline_pt), "{runs:?}");
    assert!(big.bounds.y_pt < small.bounds.y_pt, "{runs:?}");
    for run in [small, big] {
        assert!(run.baseline_pt > run.bounds.y_pt && run.baseline_pt < bottom(run.bounds));
    }

    // A transform around the text moves the baseline with it.
    let plain = layout_of("Text\n").pages[0].text[0].baseline_pt;
    let moved = layout_of("#move(dy: 30pt)[Text]\n").pages[0].text[0].baseline_pt;
    assert!(near(moved - plain, 30.0), "{plain} {moved}");
}

/// The words of a run with their left and right edges.
fn words(run: &TextRun) -> Vec<(&str, f64, f64)> {
    run.words
        .iter()
        .map(|word| {
            let text = &run.text[word.range.clone()];
            (text, word.bounds.x_pt, right(word.bounds))
        })
        .collect()
}

/// The room between one word and the next.
fn gaps(words: &[(&str, f64, f64)]) -> Vec<f64> {
    words.windows(2).map(|two| two[1].1 - two[0].2).collect()
}

#[test]
fn words_stand_where_a_justified_line_puts_them() {
    let text = "The house was painted white in spring, and the garden behind it was laid out \
                anew with roses, herbs and two old apple trees.";
    let first = |justify: bool| {
        let body = format!("#set par(justify: {justify})\n#set text(hyphenate: false)\n{text}\n");
        layout_of(&body).pages[0].text[0].clone()
    };
    let (ragged, justified) = (first(false), first(true));
    let (loose, tight) = (words(&justified), words(&ragged));
    let same =
        |words: &[(&str, f64, f64)]| words.iter().map(|w| w.0.to_owned()).collect::<Vec<_>>();
    assert_eq!(
        same(&loose),
        same(&tight),
        "the line breaks at the same word"
    );
    assert!(loose.len() > 8, "{loose:?}");
    assert_eq!(same(&loose)[..3], ["The", "house", "was"]);

    // From one edge of the text area to the other, with the same wider room between all words.
    assert!(near(loose[0].1, 20.0), "{loose:?}");
    assert!(near(loose[loose.len() - 1].2, 380.0), "{loose:?}");
    let (wide, usual) = (gaps(&loose), gaps(&tight));
    for (a, b) in wide.iter().zip(&usual) {
        assert!(
            near(*a, wide[0]) && near(*b, usual[0]),
            "{wide:?} {usual:?}"
        );
    }
    assert!(wide[0] > usual[0] + 0.05, "{wide:?} {usual:?}");
    // The words themselves are as wide as in a ragged line, and as high as their run.
    for (a, b) in loose.iter().zip(&tight) {
        assert!(near(a.2 - a.1, b.2 - b.1), "{a:?} {b:?}");
    }
    for word in &justified.words {
        assert!(near(word.bounds.y_pt, justified.bounds.y_pt));
        assert!(near(word.bounds.height_pt, justified.bounds.height_pt));
    }
}

#[test]
fn words_from_right_to_left_and_turned_words_have_their_own_places() {
    // The font has no Hebrew: the signs that stand for the letters are placed the same way.
    let layout = layout_of("#set text(dir: rtl)\nאב גדהו\n");
    let run = &layout.pages[0].text[0];
    let [(first, x0, _), (second, _, x1)] = words(run)[..] else {
        panic!("{:?}", run.words);
    };
    assert_eq!((first, second), ("אב", "גדהו"));
    assert!(
        x0 > x1,
        "the first word stands to the right: {:?}",
        run.words
    );

    // Turned by a quarter, one word stands below the other.
    let layout = layout_of("#rotate(90deg)[One two]\n");
    let run = &layout.pages[0].text[0];
    let [one, two] = &run.words[..] else {
        panic!("{:?}", run.words);
    };
    assert!(two.bounds.y_pt > bottom(one.bounds), "{:?}", run.words);
    assert!(near(two.bounds.x_pt, one.bounds.x_pt), "{:?}", run.words);
}

#[test]
fn one_long_run_of_text_counts_with_its_length_against_the_limit() {
    let mut limits = Limits::default();
    limits.max_layout_items = 100;
    let engine = Engine::builder()
        .fonts(fonts::documents())
        .limits(limits)
        .source(
            "main.typ",
            "#set page(width: auto, height: auto)\n#(\"a\" * 4000) <all>\n".to_owned(),
        )
        .unwrap()
        .build()
        .unwrap();
    let output = engine.compile(CompileRequest::new("main.typ")).unwrap();
    assert!(matches!(
        engine.layout(&output.document),
        Err(Error::Limit {
            limit_name: "layout items",
            ..
        })
    ));
}

#[test]
fn a_link_to_a_heading_on_another_page_leads_to_its_point() {
    let layout =
        layout_of("#link(<terms>)[See the terms.]\n#pagebreak()\n#v(50pt)\n= Terms <terms>\n");
    let [link] = &layout.pages[0].links[..] else {
        panic!("{:?}", layout.pages[0].links);
    };
    let LinkTarget::Point {
        page, x_pt, y_pt, ..
    } = link.target
    else {
        panic!("{link:?}");
    };
    let heading = only(one(&layout, "terms"));
    assert_eq!(page, 1);
    assert!(near(x_pt, 20.0), "{x_pt}");
    assert!((y_pt - heading.y_pt).abs() < 5.0, "{y_pt} {heading:?}");
    assert_eq!(layout.pages[1].links, []);
}

#[test]
fn a_link_over_two_lines_has_an_area_on_each() {
    let layout = layout_of("#par[#link(\"https://example.org/\")[#lorem(20)]] <p>\n");
    let links = &layout.pages[0].links;
    assert_eq!(links.len(), 2, "{links:?}");
    assert!(links[1].bounds.y_pt > bottom(links[0].bounds) - 0.01);
    assert_eq!(links[0].target, links[1].target);
    // A click area is not part of what an element draws.
    let paragraph = only(one(&layout, "p"));
    assert!(
        links
            .iter()
            .all(|link| right(link.bounds) <= right(paragraph) + 0.01)
    );
}

#[test]
fn the_walk_stops_at_its_limit() {
    let mut limits = Limits::default();
    limits.max_layout_items = 50;
    let engine = Engine::builder()
        .fonts(fonts::documents())
        .limits(limits)
        .source("main.typ", format!("{PAGE}#lorem(2000) <all>\n"))
        .unwrap()
        .build()
        .unwrap();
    let output = engine.compile(CompileRequest::new("main.typ")).unwrap();
    assert!(matches!(
        engine.layout(&output.document),
        Err(Error::Limit {
            limit_name: "layout items",
            maximum: 50,
            ..
        })
    ));
}
