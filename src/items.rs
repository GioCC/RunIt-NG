//! Pure editing operations on the nested item tree, addressed by index paths (unit-tested).

use crate::config::Item;

pub type Path = Vec<usize>;

pub fn get<'a>(root: &'a [Item], path: &[usize]) -> Option<&'a Item> {
    let (&first, rest) = path.split_first()?;
    let it = root.get(first)?;
    if rest.is_empty() {
        Some(it)
    } else if let Item::Group { items, .. } = it {
        get(items, rest)
    } else {
        None
    }
}

pub fn get_mut<'a>(root: &'a mut [Item], path: &[usize]) -> Option<&'a mut Item> {
    let (&first, rest) = path.split_first()?;
    let it = root.get_mut(first)?;
    if rest.is_empty() {
        Some(it)
    } else if let Item::Group { items, .. } = it {
        get_mut(items, rest)
    } else {
        None
    }
}

fn siblings_mut<'a>(root: &'a mut Vec<Item>, parent: &[usize]) -> Option<&'a mut Vec<Item>> {
    if parent.is_empty() {
        return Some(root);
    }
    match get_mut(root, parent)? {
        Item::Group { items, .. } => Some(items),
        _ => None,
    }
}

/// Insert after the selection (or append inside it when it is a group). Returns the new path.
pub fn insert(root: &mut Vec<Item>, sel: Option<&[usize]>, item: Item) -> Path {
    let sel = sel.filter(|p| !p.is_empty() && get(root, p).is_some());
    let Some(p) = sel else {
        root.push(item);
        return vec![root.len() - 1];
    };
    if let Some(Item::Group { items, .. }) = get_mut(root, p) {
        items.push(item);
        let mut np = p.to_vec();
        np.push(items.len() - 1);
        return np;
    }
    let (&last, parent) = p.split_last().unwrap();
    let list = siblings_mut(root, parent).unwrap();
    let at = (last + 1).min(list.len());
    list.insert(at, item);
    let mut np = parent.to_vec();
    np.push(at);
    np
}

pub fn remove(root: &mut Vec<Item>, path: &[usize]) -> Option<Item> {
    let (&last, parent) = path.split_last()?;
    let list = siblings_mut(root, parent)?;
    (last < list.len()).then(|| list.remove(last))
}

/// Swap with the neighbouring sibling (`delta` = -1 up, +1 down).
pub fn move_by(root: &mut Vec<Item>, path: &[usize], delta: isize) -> Option<Path> {
    let (&last, parent) = path.split_last()?;
    let list = siblings_mut(root, parent)?;
    let to = last as isize + delta;
    if to < 0 || to as usize >= list.len() {
        return None;
    }
    list.swap(last, to as usize);
    let mut np = parent.to_vec();
    np.push(to as usize);
    Some(np)
}

/// Move into the group that immediately precedes the item.
pub fn indent(root: &mut Vec<Item>, path: &[usize]) -> Option<Path> {
    let (&last, parent) = path.split_last()?;
    if last == 0 {
        return None;
    }
    let mut target = parent.to_vec();
    target.push(last - 1);
    if !matches!(get(root, &target), Some(Item::Group { .. })) {
        return None;
    }
    let item = remove(root, path)?;
    let Some(Item::Group { items, .. }) = get_mut(root, &target) else { return None };
    items.push(item);
    target.push(items.len() - 1);
    Some(target)
}

/// Move out of the parent group, placing the item right after it.
pub fn outdent(root: &mut Vec<Item>, path: &[usize]) -> Option<Path> {
    if path.len() < 2 {
        return None;
    }
    let (&parent_idx, grand) = path[..path.len() - 1].split_last()?;
    let item = remove(root, path)?;
    let list = siblings_mut(root, grand)?;
    let at = (parent_idx + 1).min(list.len());
    list.insert(at, item);
    let mut np = grand.to_vec();
    np.push(at);
    Some(np)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(t: &str) -> Item {
        Item::Program {
            title: t.into(),
            path: t.into(),
            args: String::new(),
            work_dir: String::new(),
            show: crate::config::ShowMode::Normal,
            icon: String::new(),
            icon_index: 0,
            window: None,
        }
    }
    fn g(t: &str, items: Vec<Item>) -> Item {
        Item::Group { title: t.into(), items }
    }
    fn title(i: &Item) -> &str {
        match i {
            Item::Program { title, .. } | Item::Group { title, .. } => title,
            Item::Separator => "-",
        }
    }
    fn names(v: &[Item]) -> String {
        v.iter()
            .map(|i| match i {
                Item::Group { title, items } => format!("{}[{}]", title, names(items)),
                other => title(other).to_string(),
            })
            .collect::<Vec<_>>()
            .join(",")
    }

    #[test]
    fn insert_rules() {
        let mut r = vec![p("a"), g("G", vec![p("x")]), p("b")];
        assert_eq!(insert(&mut r, Some(&[0]), p("n1")), vec![1]); // after a
        assert_eq!(names(&r), "a,n1,G[x],b");
        assert_eq!(insert(&mut r, Some(&[2]), p("n2")), vec![2, 1]); // inside group
        assert_eq!(insert(&mut r, Some(&[2, 0]), p("n3")), vec![2, 1]); // after x
        assert_eq!(names(&r), "a,n1,G[x,n3,n2],b");
        assert_eq!(insert(&mut r, None, p("end")), vec![4]);
        assert_eq!(insert(&mut r, Some(&[9, 9]), p("bad")), vec![5]); // invalid selection -> append
    }

    #[test]
    fn move_remove() {
        let mut r = vec![p("a"), p("b"), g("G", vec![p("x"), p("y")])];
        assert_eq!(move_by(&mut r, &[0], 1), Some(vec![1]));
        assert_eq!(names(&r), "b,a,G[x,y]");
        assert_eq!(move_by(&mut r, &[0], -1), None);
        assert_eq!(move_by(&mut r, &[2, 1], -1), Some(vec![2, 0]));
        assert_eq!(names(&r), "b,a,G[y,x]");
        assert_eq!(title(&remove(&mut r, &[2, 0]).unwrap()), "y");
        assert!(remove(&mut r, &[7]).is_none());
    }

    #[test]
    fn indent_outdent() {
        let mut r = vec![g("G", vec![]), p("a"), p("b")];
        assert_eq!(indent(&mut r, &[1]), Some(vec![0, 0]));
        assert_eq!(indent(&mut r, &[1]), Some(vec![0, 1])); // b joins the same group
        assert_eq!(names(&r), "G[a,b]");
        assert_eq!(indent(&mut r, &[0]), None); // first item has no preceding group
        assert_eq!(outdent(&mut r, &[0, 0]), Some(vec![1]));
        assert_eq!(names(&r), "G[b],a");
        assert_eq!(outdent(&mut r, &[1]), None); // already top level
        let mut s = vec![p("a"), p("b")];
        assert_eq!(indent(&mut s, &[1]), None); // previous sibling is not a group
    }
}
