//! Splits a graph into its groups of linked nodes.

use crate::Graph;

/// Nodes linked to each other, directly or through others.
pub(crate) struct Group {
    /// Its nodes in the whole graph, by ID.
    pub nodes: Vec<u32>,
    /// The group as a graph of its own, in the order of `nodes`.
    pub graph: Graph,
}

fn root(parents: &mut [u32], mut node: u32) -> u32 {
    while parents[node as usize] != node {
        parents[node as usize] = parents[parents[node as usize] as usize];
        node = parents[node as usize];
    }
    node
}

/// The groups of two or more, the largest first, and the nodes with no
/// link, by ID. Nothing here depends on the order of the graph's nodes or
/// links.
pub(crate) fn split(graph: &Graph) -> (Vec<Group>, Vec<u32>) {
    let count = graph.len();
    let mut parents: Vec<u32> = (0..count as u32).collect();
    for [a, b] in &graph.links {
        let (a, b) = (root(&mut parents, *a), root(&mut parents, *b));
        parents[a.max(b) as usize] = a.min(b);
    }
    let mut order: Vec<u32> = (0..count as u32).collect();
    order.sort_unstable_by_key(|node| graph.ids[*node as usize]);
    let mut group_of_root = vec![u32::MAX; count];
    let mut members: Vec<Vec<u32>> = Vec::new();
    for node in order {
        let root = root(&mut parents, node) as usize;
        if group_of_root[root] == u32::MAX {
            group_of_root[root] = members.len() as u32;
            members.push(Vec::new());
        }
        members[group_of_root[root] as usize].push(node);
    }
    let (mut groups, alone): (Vec<_>, Vec<_>) =
        members.into_iter().partition(|nodes| nodes.len() > 1);
    groups.sort_by_key(|nodes| std::cmp::Reverse(nodes.len()));
    let alone = alone.into_iter().flatten().collect();

    let mut place = vec![(u32::MAX, 0u32); count];
    for (index, nodes) in groups.iter().enumerate() {
        for (inside, node) in nodes.iter().enumerate() {
            place[*node as usize] = (index as u32, inside as u32);
        }
    }
    let mut links: Vec<Vec<[u32; 2]>> = vec![Vec::new(); groups.len()];
    for [a, b] in &graph.links {
        let ((group, a), (_, b)) = (place[*a as usize], place[*b as usize]);
        links[group as usize].push([a.min(b), a.max(b)]);
    }
    let groups = groups
        .into_iter()
        .zip(links)
        .map(|(nodes, mut links)| {
            links.sort_unstable();
            links.dedup();
            let graph = Graph {
                ids: nodes.iter().map(|node| graph.ids[*node as usize]).collect(),
                radii: nodes
                    .iter()
                    .map(|node| graph.radii[*node as usize])
                    .collect(),
                links,
            };
            Group { nodes, graph }
        })
        .collect();
    (groups, alone)
}
