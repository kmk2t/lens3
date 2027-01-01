//! Takes the nodes of an X3D from its XML.

use crate::tree::{DEPTH, Id, Item, Tree};
use miru3d_glb_writer::Failure;
use roxmltree::{Document, Node};

pub fn read<'a>(doc: &'a Document<'a>) -> Result<Tree<'a>, Failure> {
    let root = doc.root_element();
    let mut tree = Tree {
        format: match root.attribute("version") {
            Some(version) => format!("X3D {version}"),
            None => "X3D".into(),
        },
        unit: 1.0,
        ..Tree::default()
    };
    let inner = |name: &'static str| {
        let all = root.children().filter(move |e| e.has_tag_name_any(name));
        all.flat_map(|e| e.children()).filter(Node::is_element)
    };
    for e in inner("head") {
        let length = e.has_tag_name_any("unit") && e.attribute("category") == Some("length");
        let size = e.attribute("conversionFactor");
        let size = size.and_then(|v| v.trim().parse().ok());
        if let Some(size) = size.filter(|v: &f32| length && v.is_normal()) {
            tree.unit = size;
        }
    }
    // A page may have the scene without the element around it.
    for e in inner("Scene") {
        let node = element(&mut tree, e, 0)?;
        tree.tops.extend(node);
    }
    Ok(tree)
}

trait Named {
    fn has_tag_name_any(&self, name: &str) -> bool;
}

impl Named for Node<'_, '_> {
    /// Whatever the namespace is, which some files give
    fn has_tag_name_any(&self, name: &str) -> bool {
        self.tag_name().name() == name
    }
}

fn element<'a>(tree: &mut Tree<'a>, e: Node<'a, 'a>, depth: usize) -> Result<Option<Id>, Failure> {
    if depth > DEPTH {
        return Err(Failure::too_large("the nodes lie too deep in each other"));
    }
    if let Some(name) = e.attribute("USE") {
        return Ok(tree.named.get(name).copied());
    }
    let kind = e.tag_name().name();
    tree.grow(5 + e.attributes().len())?;
    match kind {
        "ROUTE" => {
            let ends = ["fromNode", "fromField", "toNode", "toField"];
            tree.routes.push(ends.map(|n| e.attribute(n).unwrap_or("")));
            return Ok(None);
        }
        "ProtoDeclare" | "ExternProtoDeclare" | "Script" => return Ok(None),
        _ => {}
    }
    let mut item = Item {
        kind: if kind == "ProtoInstance" {
            "PROTO"
        } else {
            kind
        },
        name: e.attribute("DEF").unwrap_or(""),
        fields: e.attributes().map(|a| (a.name(), a.value())).collect(),
        nodes: vec![],
    };
    for child in e.children().filter(Node::is_element) {
        let mut node = element(tree, child, depth + 1)?;
        if node.is_none() && child.has_attribute("USE") {
            node = tree.gap(kind);
        }
        let field = child.attribute("containerField").unwrap_or("");
        item.nodes.extend(node.map(|n| (field, n)));
    }
    Ok(Some(tree.add(item)))
}
