//! The layout's promises: the same graph gives the same picture, a change
//! moves only what surrounds it, and nodes don't overlap.

use graph_layout::{Drag, Graph, Neighbours, Point, arrange, update};

/// `groups` stars of 30 nodes, each also a chain, and 10 nodes alone.
fn graph(groups: u32) -> Graph {
    let mut links = Vec::new();
    for group in 0..groups {
        let first = group * 30;
        for node in 1..30 {
            links.push([first, first + node]);
            if node > 1 && node % 3 == 0 {
                links.push([first + node - 1, first + node]);
            }
        }
        if group > 0 && group % 2 == 1 {
            links.push([first - 25, first + 5]);
        }
    }
    let count = groups * 30 + 10;
    let mut graph = Graph {
        ids: (0..u64::from(count))
            .map(|id| id * 7_919 % 100_003)
            .collect(),
        radii: Vec::new(),
        links,
    };
    graph.radii = graph
        .degrees()
        .iter()
        .map(|links| 3.0 + (*links as f32).sqrt())
        .collect();
    graph
}

fn place(graph: &Graph) -> Vec<Point> {
    arrange(graph, &mut |_| true).unwrap()
}

#[test]
fn the_order_of_files_and_links_changes_nothing() {
    let graph = graph(8);
    let count = graph.len();
    let places = place(&graph);
    assert_eq!(places, place(&graph));
    let to = |node: u32| (node as usize * 77 % count) as u32;
    let mut mixed = graph.clone();
    for node in 0..count {
        mixed.ids[to(node as u32) as usize] = graph.ids[node];
        mixed.radii[to(node as u32) as usize] = graph.radii[node];
    }
    mixed.links = graph
        .links
        .iter()
        .rev()
        .map(|[a, b]| [to(*b), to(*a)])
        .collect();
    let other = place(&mixed);
    for node in 0..count {
        assert_eq!(places[node], other[to(node as u32) as usize]);
    }
}

#[test]
fn no_two_nodes_overlap() {
    let graph = graph(8);
    let places = place(&graph);
    for a in 0..graph.len() {
        for b in 0..a {
            let away = (places[a][0] - places[b][0]).hypot(places[a][1] - places[b][1]);
            assert!(
                away > graph.radii[a] + graph.radii[b] - 0.5,
                "{a} and {b}: {away}"
            );
        }
    }
}

#[test]
fn a_new_node_moves_only_what_surrounds_it() {
    let mut graph = graph(8);
    let places = place(&graph);
    let node = graph.len() as u32;
    graph.ids.push(99_999_999);
    graph.radii.push(4.0);
    graph.links.push([5, node]);
    let mut before: Vec<Option<Point>> = places.iter().copied().map(Some).collect();
    before.push(None);
    let after = update(&graph, &before, &[5]);
    for other in 60..node as usize {
        assert_eq!(places[other], after[other], "{other} moved");
    }
    let near = (after[5][0] - after[node as usize][0]).hypot(after[5][1] - after[node as usize][1]);
    assert!(near < 120.0, "the new node is {near} away");
}

#[test]
fn a_pull_moves_neighbours_and_then_rests() {
    let graph = graph(2);
    let mut places = place(&graph);
    let before = places.clone();
    let mut drag = Drag::new(0, &places, &Neighbours::new(graph.len(), &graph.links));
    let to = [before[0][0] + 100.0, before[0][1]];
    let mut frames = 0;
    while drag.step(to, 1.0 / 60.0, &mut places) || frames == 0 {
        frames += 1;
        assert!(frames < 240, "it never rests");
    }
    assert_eq!(places[0], to);
    assert!(places[1][0] - before[1][0] > 20.0, "a leaf follows");
    assert_eq!(places[65], before[65], "an unlinked node stays");
}
