/// The sidebar keeps only the root's `viewBox` and draws on `fill="none"`:
/// paint set on the root is lost, so it has to sit on the shapes.
#[test]
fn the_sidebar_icon_keeps_its_paint_when_the_ide_drops_the_root_attributes() {
    let svg = include_str!("../icons/view.svg");
    let root = &svg[..svg.find('>').unwrap()];
    for attribute in [" fill=", " stroke"] {
        assert!(!root.contains(attribute), "{attribute} on the root: {root}");
    }
}
