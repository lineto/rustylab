//! FontLab JSON files: what they say, and edits that leave the rest alone.
//! `data/Trip.vfj` is a small two-master test font as FontLab 8 saved it.

use std::collections::BTreeMap;

use rustylab::{Content, Error, Font, Group, Kerning, Layer, NodeKind, Spacing, Transform, Vfj};

const TRIP: &str = include_str!("data/Trip.vfj");

fn trip() -> Vfj {
    Vfj::parse(TRIP).unwrap()
}

/// A one-master font around the given glyphs.
fn font_of(glyphs: &str) -> String {
    format!(
        r#"{{"version":8,"font":{{"upm":1000,"glyphs":[{glyphs}],"masters":[{{"fontMaster":{{"name":"Regular"}}}}]}}}}"#
    )
}

/// A glyph `a` with one layer that holds the given fields.
fn glyph_of(layer: &str) -> String {
    format!(r#"{{"name":"a","layers":[{{"name":"Regular",{layer}}}]}}"#)
}

fn layer<'a>(font: &'a Font, glyph: &str, name: &str) -> &'a Layer {
    let glyph = font.glyphs.iter().find(|each| each.name == glyph).unwrap();
    glyph.layers.iter().find(|each| each.name == name).unwrap()
}

fn spacing(glyph: &str, layer: &str, left: f64, right: f64) -> Spacing {
    Spacing { glyph: glyph.into(), layer: layer.into(), left, right }
}

/// The font of `glyphs` after an edit of its layer `Regular`.
fn spaced(glyphs: &str, changes: &[Spacing]) -> String {
    let mut file = Vfj::parse(&font_of(glyphs)).unwrap();
    file.space(changes).unwrap();
    file.text().to_owned()
}

/// The lines that differ, before and after, up to the first line `end`.
fn changed_lines(before: &str, after: &str, end: &str) -> Vec<(String, String)> {
    let (before, after) = (before.split(end).next().unwrap(), after.split(end).next().unwrap());
    assert_eq!(before.lines().count(), after.lines().count());
    let pairs = before.lines().zip(after.lines()).filter(|(old, new)| old != new);
    pairs.map(|(old, new)| (old.trim().to_owned(), new.trim().to_owned())).collect()
}

fn lines(changes: &[(&str, &str)]) -> Vec<(String, String)> {
    changes.iter().map(|(old, new)| (old.to_string(), new.to_string())).collect()
}

#[test]
fn reads_masters_and_axes() {
    let font = trip().font().unwrap();
    assert_eq!(font.units_per_em, 1000.0);
    let axis = &font.axes[0];
    assert_eq!((axis.name.as_str(), axis.short_name.as_str(), axis.tag.as_str()), ("weight", "wt", "wght"));
    assert_eq!((axis.minimum, axis.default, axis.maximum), (300.0, 300.0, 700.0));
    let masters: Vec<(&str, f64)> = font.masters.iter().map(|m| (m.name.as_str(), m.location["wt"])).collect();
    assert_eq!(masters, [("Light", 300.0), ("Bold", 700.0)]);
}

#[test]
fn reads_names_heights_and_features() {
    let font = trip().font().unwrap();
    assert_eq!(font.family, "Trip");
    let light = &font.masters[0];
    assert_eq!((light.ascender, light.descender), (800.0, -200.0));
    assert_eq!((light.cap_height, light.x_height, light.italic_angle), (700.0, 500.0, 0.0));
    assert_eq!(font.classes, [("caps".to_owned(), ["A", "O", "T", "V"].map(str::to_owned).to_vec())]);
    let code = "languagesystem DFLT dflt;\nlanguagesystem latn dflt;\n";
    assert_eq!(font.features, [code, "feature ss01 {\n  sub A by Asmall;\n} ss01;\n"]);
}

#[test]
fn reads_glyphs_with_outlines_components_and_anchors() {
    let font = trip().font().unwrap();
    let names: Vec<&str> = font.glyphs.iter().map(|glyph| glyph.name.as_str()).collect();
    assert_eq!(names, ["A", "V", "O", "T", "acutecomb", "Aacute", "Oacute", "Vturned", "Asmall", "space"]);
    assert_eq!(font.glyphs[0].unicodes, [0x41]);

    let o = layer(&font, "O", "Light");
    assert_eq!(o.advance, 698.0);
    let Content::Outline(contours) = &o.shapes[0].content else { panic!("{o:?}") };
    let first: Vec<_> = contours[0].nodes[..4].iter().map(|n| (n.x, n.y, n.kind, n.is_smooth)).collect();
    let expected = [
        (343.0, -10.0, NodeKind::OnCurve, true),
        (178.0, -10.0, NodeKind::Cubic, false),
        (43.0, 152.0, NodeKind::Cubic, false),
        (43.0, 350.0, NodeKind::OnCurve, true),
    ];
    assert_eq!(first, expected);
    // The last segment closes the contour, so it ends in a handle:
    assert_eq!(contours[0].nodes.last().unwrap().kind, NodeKind::Cubic);
    assert!(contours[0].is_closed);

    let accented = layer(&font, "Oacute", "Bold");
    let Content::Component { glyph, .. } = &accented.shapes[1].content else { panic!("{accented:?}") };
    assert_eq!((glyph.as_str(), accented.shapes[1].transform.x_offset), ("acutecomb", 350.0));
    let a = layer(&font, "A", "Light");
    assert_eq!((a.anchors[0].name.as_str(), a.anchors[0].x, a.anchors[0].y), ("top", 320.0, 700.0));
}

#[test]
fn reads_quadratic_fractional_open_and_named_nodes() {
    let nodes = r#""0.5 -3.25 {n:'a  b'}","50 420 o","180 500 o","300 480 s","420 0""#;
    let text = font_of(&glyph_of(&format!(
        r#""elements":[{{"elementData":{{"contours":[{{"open":true,"nodes":[{nodes}]}}]}}}}]"#
    )));
    let font = Vfj::parse(&text).unwrap().font().unwrap();
    let Content::Outline(contours) = &layer(&font, "a", "Regular").shapes[0].content else { panic!() };
    let kinds: Vec<NodeKind> = contours[0].nodes.iter().map(|node| node.kind).collect();
    assert_eq!(
        kinds,
        [NodeKind::OnCurve, NodeKind::Quadratic, NodeKind::Quadratic, NodeKind::OnCurve, NodeKind::OnCurve]
    );
    assert_eq!((contours[0].nodes[0].x, contours[0].nodes[0].y), (0.5, -3.25));
    assert!(!contours[0].is_closed);
}

#[test]
fn reads_shared_shapes_and_shape_groups() {
    let text = font_of(&glyph_of(
        r#""autoRecipe":"x","flags":16,"metricsLeft":"=b","elements":[
        {"elementData":{"id":"stem","contours":[{"nodes":["0 0","0 9","9 0"]}]}},
        {"elementData":"stem","transform":{"xOffset":300}},
        {"elementData":{"href":"stem"},"transform":{"xOffset":400}},
        {"elementData":{"composite":{"includes":[{"component":{"glyphName":"b","layerName":"Bold"}}]}}},
        {"elementData":{"image":{}}}]"#,
    ));
    let font = Vfj::parse(&text).unwrap().font().unwrap();
    let layer = layer(&font, "a", "Regular");
    assert!(layer.is_automatic && layer.has_linked_metrics);
    let shapes = &layer.shapes;
    assert!(matches!(&shapes[0].content, Content::Outline(contours) if contours[0].nodes.len() == 3));
    assert_eq!(shapes[1].content, shapes[0].content);
    assert_eq!(shapes[1].transform, Transform { x_offset: 300.0, ..Transform::default() });
    assert_eq!(shapes[2].content, shapes[0].content);
    let Content::Group(inner) = &shapes[3].content else { panic!("{shapes:?}") };
    assert_eq!(inner[0].content, Content::Component { glyph: "b".into(), layer: Some("Bold".into()) });
    assert_eq!(shapes[4].content, Content::Other("image".into()));
}

#[test]
fn reads_kerning_groups_and_pairs() {
    let font = trip().font().unwrap();
    let kerning = &font.masters[0].kerning;
    assert_eq!(kerning.groups.len(), 6);
    let expected = Group {
        name: "public.kern1.A".into(),
        is_first: true,
        is_second: false,
        glyphs: vec!["A".into(), "Aacute".into()],
    };
    assert_eq!(kerning.groups[0], expected);
    assert_eq!(kerning.pairs.len(), 24);
    assert_eq!(kerning.pairs[&("@public.kern1.A".into(), "T".into())], -85.0);
    assert_eq!(font.masters[1].kerning.pairs[&("@public.kern1.A".into(), "T".into())], -65.0);
}

#[test]
fn refuses_what_it_cannot_read() {
    assert!(matches!(Vfj::parse("no json"), Err(Error::Malformed(_))));
    assert!(matches!(Vfj::parse("{\"version\":8} x"), Err(Error::Malformed(_))));
    assert_eq!(Vfj::parse(r#"{"version":9,"font":{}}"#).unwrap_err(), Error::Version("9".into()));
    let deep = format!(r#"{{"version":8,"font":{}"#, "[".repeat(100_000));
    assert!(matches!(Vfj::parse(&deep), Err(Error::Malformed(_))));
}

#[test]
fn damaged_positions_are_refused() {
    for node in ["1", "1 x", "1 2 {n:'a'}é", "1 2  "] {
        let glyph = glyph_of(&format!(r#""elements":[{{"elementData":{{"contours":[{{"nodes":["{node}"]}}]}}}}]"#));
        let font = Vfj::parse(&font_of(&glyph)).unwrap().font();
        assert!(matches!(font, Err(Error::Malformed(_))), "{node}: {font:?}");
    }
    let glyph = glyph_of(r#""anchors":[{"name":"top","point":"1 x 2"}]"#);
    assert!(matches!(Vfj::parse(&font_of(&glyph)).unwrap().font(), Err(Error::Malformed(_))));
}

#[test]
fn a_shape_inside_itself_is_refused() {
    let text = font_of(&glyph_of(
        r#""elements":[{"elementData":{"id":"x","composite":{"includes":[{"elementData":"x"}]}}}]"#,
    ));
    let mut file = Vfj::parse(&text).unwrap();
    assert!(matches!(file.font(), Err(Error::Malformed(_))));
    file.space(&[spacing("a", "Regular", 5.0, 0.0)]).unwrap();
}

#[test]
fn shapes_that_multiply_are_refused() {
    let mut elements = vec![r#"{"elementData":{"id":"x0","contours":[{"nodes":["0 0"]}]}}"#.to_owned()];
    for level in 1..40 {
        let inner = format!(r#"{{"elementData":"x{}"}}"#, level - 1);
        let includes = format!("{inner},{inner}");
        elements.push(format!(r#"{{"elementData":{{"id":"x{level}","composite":{{"includes":[{includes}]}}}}}}"#));
    }
    let text = font_of(&glyph_of(&format!(r#""elements":[{}]"#, elements.join(","))));
    assert!(matches!(Vfj::parse(&text).unwrap().font(), Err(Error::Malformed(_))));
}

#[test]
fn reads_the_advance_of_a_glyph_without_layers() {
    let font = Vfj::parse(&font_of(r#"{"name":".notdef","advanceWidth":250}"#)).unwrap().font().unwrap();
    assert_eq!((font.glyphs[0].advance, font.glyphs[0].layers.len()), (Some(250.0), 0));
}

#[test]
fn a_component_inside_a_shared_group_is_not_guessed_at() {
    let base = r#"{"name":"b","layers":[{"name":"Regular","advanceWidth":100}]}"#;
    let glyph = glyph_of(
        r#""elements":[{"elementData":{"id":"x","composite":{"includes":[{"component":{"glyphName":"b"}}]}}}]"#,
    );
    let mut file = Vfj::parse(&font_of(&format!("{base},{glyph}"))).unwrap();
    let result = file.space(&[spacing("b", "Regular", 5.0, 0.0)]);
    assert!(matches!(result, Err(Error::Unsupported { glyph, .. }) if glyph == "a"));
}

#[test]
fn spacing_changes_only_its_own_numbers() {
    let mut file = trip();
    file.space(&[spacing("A", "Light", 12.0, -5.0)]).unwrap();
    let expected = lines(&[
        ("\"advanceWidth\":630,", "\"advanceWidth\":637,"),
        ("\"50 0\",", "\"62 0\","),
        ("\"300 700\",", "\"312 700\","),
        ("\"340 700\",", "\"352 700\","),
        ("\"590 0\",", "\"602 0\","),
        ("\"550 0\",", "\"562 0\","),
        ("\"320 600\",", "\"332 600\","),
        ("\"90 0\"", "\"102 0\""),
        ("\"position\":320", "\"position\":332"),
        ("\"center\":\"120 200\",", "\"center\":\"132 200\","),
        ("\"point\":\"320 700\"", "\"point\":\"332 700\""),
        ("\"point\":\"320 0\"", "\"point\":\"332 0\""),
    ]);
    assert_eq!(changed_lines(TRIP, file.text(), "\"name\":\"Aacute\""), expected);
    // Aacute takes A as a component and moves back:
    let moved = r#"
              {
                "component":{
                  "glyphName":"A"
                },
                "transform":{
                  "xOffset":-12
                }
              },"#;
    assert!(file.text().contains(moved));
    let font = file.font().unwrap();
    let base = &layer(&font, "Aacute", "Light").shapes[0];
    assert_eq!(base.transform.x_offset, -12.0);
    assert_eq!(layer(&font, "Aacute", "Light").advance, 630.0);
    assert_eq!(layer(&font, "Aacute", "Bold").shapes[0].transform.x_offset, 0.0);
}

#[test]
fn no_change_keeps_every_byte() {
    let mut file = trip();
    file.space(&[spacing("A", "Light", 0.0, 0.0), spacing("nothere", "Light", 9.0, 9.0)]).unwrap();
    let font = file.font().unwrap();
    for master in font.masters {
        file.set_kerning(&master.name, &master.kerning).unwrap();
    }
    assert_eq!(file.text(), TRIP);
}

#[test]
fn a_component_moves_back_inside_its_transform() {
    let base = r#"{"name":"b","layers":[{"name":"Regular","advanceWidth":100}]}"#;
    let turned = glyph_of(
        r#""elements":[{"component":{"glyphName":"b"},"transform":{"xScale":-1,"xyScale":0.5,"yScale":-1,"xOffset":100}}]"#,
    );
    let changes = [spacing("b", "Regular", 10.0, 0.0), spacing("a", "Regular", 3.0, 0.0)];
    let text = spaced(&format!("{base},{turned}"), &changes);
    assert!(text.contains(r#"{"xScale":-1,"xyScale":0.5,"yScale":-1,"xOffset":113,"yOffset":-5}"#), "{text}");
    assert!(text.contains(r#""advanceWidth":3"#), "{text}");
}

#[test]
fn a_shared_shape_moves_by_its_places() {
    let glyph = glyph_of(
        r#""advanceWidth":500,"elements":[{"elementData":{"id":"stem","contours":[{"nodes":["0 0","0 9","9 0"]}]}},{"elementData":"stem","transform":{"xOffset":300}}]"#,
    );
    let text = spaced(&glyph, &[spacing("a", "Regular", 20.0, 0.0)]);
    let expected = glyph_of(
        r#""advanceWidth":520,"elements":[{"elementData":{"id":"stem","contours":[{"nodes":["0 0","0 9","9 0"]}]},"transform":{"xOffset":20}},{"elementData":"stem","transform":{"xOffset":320}}]"#,
    );
    assert_eq!(text, font_of(&expected));
}

#[test]
fn a_shape_group_moves_as_one() {
    let base = r#"{"name":"b","layers":[{"name":"Regular","advanceWidth":100}]}"#;
    let glyph = glyph_of(
        r#""advanceWidth":500,"elements":[{"elementData":{"composite":{"includes":[{"component":{"glyphName":"b"}},{"elementData":{"contours":[{"nodes":["0 0"]}]}}]}},"transform":{"xOffset":7}}]"#,
    );
    let changes = [spacing("b", "Regular", 10.0, 0.0), spacing("a", "Regular", 20.0, 0.0)];
    let text = spaced(&format!("{base},{glyph}"), &changes);
    let expected = glyph_of(
        r#""advanceWidth":520,"elements":[{"elementData":{"composite":{"includes":[{"component":{"glyphName":"b"},"transform":{"xOffset":-10}},{"elementData":{"contours":[{"nodes":["0 0"]}]}}]}},"transform":{"xOffset":27}}]"#,
    );
    assert!(text.contains(&expected), "{text}");
}

#[test]
fn guidelines_hints_and_anchors_without_a_position_move_from_zero() {
    let glyph = glyph_of(
        r#""advanceWidth":100,"hints":[{"vertical":true,"thickness":50},{"horizontal":true,"position":4}],"guidelines":[{"vector":"100 -26"}],"anchors":[{"name":"top"}]"#,
    );
    let text = spaced(&glyph, &[spacing("a", "Regular", 6.5, 0.0)]);
    let expected = glyph_of(
        r#""advanceWidth":106.5,"hints":[{"vertical":true,"thickness":50,"position":6.5},{"horizontal":true,"position":4}],"guidelines":[{"vector":"100 -26","center":"6.5 0"}],"anchors":[{"name":"top","point":"6.5 0"}]"#,
    );
    assert_eq!(text, font_of(&expected));
}

#[test]
fn fractions_stay_short_and_node_names_stay() {
    let glyph = glyph_of(
        r#""advanceWidth":0.1,"elements":[{"elementData":{"contours":[{"nodes":["0.1 5 {n:'1  2'}","1 2  3.7 4  5 6 s"]}]}}]"#,
    );
    let text = spaced(&glyph, &[spacing("a", "Regular", 0.2, 0.0)]);
    assert!(text.contains(r#""nodes":["0.3 5 {n:'1  2'}","1.2 2  3.9 4  5.2 6 s"]"#), "{text}");
    assert!(text.contains(r#""advanceWidth":0.3"#), "{text}");
}

#[test]
fn a_shape_shared_as_a_whole_is_not_guessed_at() {
    let glyph = glyph_of(r#""advanceWidth":10,"elements":["elsewhere"]"#);
    let mut file = Vfj::parse(&font_of(&glyph)).unwrap();
    let before = file.text().to_owned();
    let result = file.space(&[spacing("a", "Regular", 5.0, 0.0)]);
    assert!(matches!(result, Err(Error::Unsupported { glyph, .. }) if glyph == "a"));
    assert_eq!(file.text(), before);
}

#[test]
fn kerning_changes_only_its_own_rows() {
    let mut file = trip();
    let mut kerning = file.font().unwrap().masters[0].kerning.clone();
    kerning.pairs.insert(("@public.kern1.A".into(), "T".into()), -90.0);
    kerning.pairs.insert(("V".into(), "V".into()), 12.5);
    kerning.pairs.remove(&("Aacute".into(), "V".into()));
    kerning.groups[0].glyphs.push("Asmall".into());
    file.set_kerning("Light", &kerning).unwrap();

    let font = file.font().unwrap();
    assert_eq!(font.masters[0].kerning, kerning);
    assert_eq!(font.masters[1], trip().font().unwrap().masters[1]);
    let before: Vec<&str> = TRIP.lines().collect();
    let after: Vec<&str> = file.text().lines().collect();
    let added: Vec<&str> = after.iter().filter(|line| !before.contains(line)).map(|line| line.trim()).collect();
    let expected = ["\"Aacute\",", "\"Asmall\"", "\"T\":\"-90\",", "\"V\":{", "\"V\":\"12.5\""];
    assert_eq!(added, expected);
    assert!(file.text().contains("\n              \"V\":{\n                \"V\":\"12.5\"\n              }\n"));
    // Three lines gone with the row of Aacute, one new member, three new for V:
    assert_eq!(after.len(), before.len() + 1);
}

#[test]
fn an_untouched_value_keeps_its_addition() {
    let text = r#"{"version":8,"font":{"glyphs":[],"masters":[{"fontMaster":{"name":"R","kerning":{"pairs":{"a":{"b":"2000;1","c":"5"}}}}}]}}"#;
    let mut file = Vfj::parse(text).unwrap();
    let mut kerning = file.font().unwrap().masters[0].kerning.clone();
    assert_eq!(kerning.pairs[&("a".into(), "b".into())], 2000.0);
    kerning.pairs.insert(("a".into(), "c".into()), 6.0);
    file.set_kerning("R", &kerning).unwrap();
    assert_eq!(file.text(), text.replace("\"5\"", "\"6\""));
}

#[test]
fn a_group_keeps_what_else_it_holds() {
    let text = r#"{"version":8,"font":{"glyphs":[],"masters":[{"fontMaster":{"name":"R","kerning":{"kerningClasses":[{"name":"q","1st":true,"colorFlag":3,"names":["a"]}]}}}]}}"#;
    let mut file = Vfj::parse(text).unwrap();
    let mut kerning = file.font().unwrap().masters[0].kerning.clone();
    kerning.groups[0].glyphs = vec!["a".into(), "é\"".into()];
    file.set_kerning("R", &kerning).unwrap();
    assert_eq!(file.text(), text.replace(r#"["a"]"#, r#"["a","é\""]"#));
}

#[test]
fn a_master_without_kerning_takes_it() {
    let mut file = Vfj::parse(&font_of("")).unwrap();
    let group = Group { name: "o".into(), is_first: true, is_second: true, glyphs: vec!["o".into()] };
    let pairs = BTreeMap::from([(("@o".into(), "@o".into()), 4.0)]);
    let kerning = Kerning { groups: vec![group], pairs };
    file.set_kerning("Regular", &kerning).unwrap();
    assert_eq!(file.font().unwrap().masters[0].kerning, kerning);
    assert_eq!(file.set_kerning("Bold", &kerning), Err(Error::UnknownMaster("Bold".into())));
}

/// A font with one master `R` that holds the given kerning.
fn kerned(kerning: &str) -> String {
    format!(r#"{{"version":8,"font":{{"glyphs":[],"masters":[{{"fontMaster":{{"name":"R","kerning":{kerning}}}}}]}}}}"#)
}

#[test]
fn a_master_with_empty_kerning_takes_groups_and_pairs() {
    let group = Group { name: "o".into(), is_first: true, is_second: false, glyphs: vec!["o".into()] };
    let pairs = BTreeMap::from([(("@o".into(), "T".into()), 4.0)]);
    let kerning = Kerning { groups: vec![group], pairs };
    // FontLab writes the first for a font without kerning:
    for held in ["{}", "{\n}", "null"] {
        let mut file = Vfj::parse(&kerned(held)).unwrap();
        file.set_kerning("R", &kerning).unwrap();
        assert_eq!(file.font().unwrap().masters[0].kerning, kerning, "{held}");
    }
}

#[test]
fn a_group_without_glyphs_takes_some() {
    let text = kerned(r#"{"kerningClasses":[{"name":"q","1st":true,"colorFlag":3}]}"#);
    let mut file = Vfj::parse(&text).unwrap();
    let mut kerning = file.font().unwrap().masters[0].kerning.clone();
    kerning.groups[0].glyphs = vec!["a".into()];
    file.set_kerning("R", &kerning).unwrap();
    assert_eq!(file.text(), text.replace(r#""colorFlag":3"#, r#""colorFlag":3,"names":["a"]"#));
}

#[test]
fn values_that_are_not_finite_are_refused() {
    let mut file = trip();
    let mut kerning = file.font().unwrap().masters[0].kerning.clone();
    for value in [f64::NAN, f64::INFINITY] {
        kerning.pairs.insert(("A".into(), "V".into()), value);
        assert_eq!(file.set_kerning("Light", &kerning), Err(Error::NotFinite));
        assert_eq!(file.space(&[spacing("A", "Light", value, 0.0)]), Err(Error::NotFinite));
        assert_eq!(file.space(&[spacing("A", "Light", 0.0, value)]), Err(Error::NotFinite));
    }
    assert_eq!(file.text(), TRIP);
    for text in [
        kerned(r#"{"pairs":{"a":{"b":"NaN"}}}"#),
        font_of(&glyph_of(r#""anchors":[{"name":"top","point":"inf 0"}]"#)),
    ] {
        assert!(matches!(Vfj::parse(&text).unwrap().font(), Err(Error::Malformed(_))), "{text}");
    }
}

#[test]
fn a_moved_component_in_a_shared_shape_is_not_guessed_at() {
    let base = r#"{"name":"b","layers":[{"name":"Regular","advanceWidth":100}]}"#;
    let group = r#"{"id":"x","composite":{"includes":[{"component":{"glyphName":"b"}}]}}"#;
    // The group stands in a layer without a change, where nothing moves:
    let other = format!(
        r#"{{"name":"c","layers":[{{"name":"Bold","elements":[{{"elementData":{group}}},{{"id":"y","elementData":"x"}}]}}]}}"#
    );
    for element in [
        r#"{"elementData":"x"}"#,
        r#"{"elementData":{"href":"x"}}"#,
        r#""y""#,
        r#"{"id":"z","component":{"glyphName":"b"}}"#,
        r#"{"elementData":{"composite":{"includes":[{"elementData":"x"}]}}}"#,
    ] {
        let glyph = glyph_of(&format!(r#""elements":[{element}]"#));
        let mut file = Vfj::parse(&font_of(&format!("{base},{other},{glyph}"))).unwrap();
        let before = file.text().to_owned();
        let result = file.space(&[spacing("b", "Regular", 5.0, 0.0)]);
        assert!(matches!(&result, Err(Error::Unsupported { glyph, .. }) if glyph == "a"), "{element}: {result:?}");
        assert_eq!(file.text(), before);
        // Its right side moves no component:
        file.space(&[spacing("b", "Regular", 0.0, 5.0)]).unwrap();
    }
}
