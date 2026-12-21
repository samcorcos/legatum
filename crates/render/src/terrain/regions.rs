//! Connected regions of forest, hills and mountains (`computeRegions` in `app/src/map/organicTerrain.ts`): what the
//! land painter needs of them (ids, edge distance, kind, size, tiles). The spines and sprite plans the web builds on
//! top are for the feature sprites, which this painter does not draw.

use legatum_core::types::Terrain;

use crate::noise::neighbor_index;

/// Regions this size or smaller keep the one-cluster-per-hex look: no underlay wash, and a lone peak's hex takes
/// its neighbours' ground colour.
pub const SMALL_REGION: usize = 3;
const EDGE_CAP: i8 = 7;

/// The organic kind of a terrain (`organicKind`).
pub fn organic_kind(t: Option<Terrain>) -> Option<Terrain> {
    t.filter(|t| matches!(t, Terrain::Forest | Terrain::Hills | Terrain::Mountains))
}

#[derive(Clone)]
pub struct Regions {
    /// Region id per tile, -1 for none.
    pub id: Vec<i32>,
    /// Hex steps from the tile to the nearest tile outside its region (0 = on the edge), capped at 7; -1 outside.
    pub edge: Vec<i8>,
    pub kind: Vec<Terrain>,
    pub size: Vec<usize>,
    /// Each region's tiles, ascending.
    pub tiles: Vec<Vec<usize>>,
}

/// Connected components per feature kind. A tile is on the edge when any in-map neighbour is not in its region
/// (unexplored neighbours count as outside); off-map neighbours do not make an edge.
pub fn compute_regions(w: i32, h: i32, kind_at: impl Fn(usize) -> Option<Terrain>) -> Regions {
    let n = (w * h) as usize;
    let mut id = vec![-1i32; n];
    let mut edge = vec![-1i8; n];
    let kinds: Vec<Option<Terrain>> = (0..n).map(&kind_at).collect();
    let (mut kind, mut size, mut tiles) = (Vec::new(), Vec::new(), Vec::new());
    let mut stack = Vec::new();
    for i in 0..n {
        let Some(k) = kinds[i] else { continue };
        if id[i] >= 0 {
            continue;
        }
        let r = kind.len() as i32;
        let mut list = Vec::new();
        id[i] = r;
        stack.push(i);
        while let Some(a) = stack.pop() {
            list.push(a);
            for e in 0..6 {
                if let Some(b) = neighbor_index(a, e, w, h)
                    && id[b] < 0
                    && kinds[b] == Some(k)
                {
                    id[b] = r;
                    stack.push(b);
                }
            }
        }
        list.sort_unstable();
        kind.push(k);
        size.push(list.len());
        tiles.push(list);
    }
    let mut queue = Vec::new();
    for i in 0..n {
        if id[i] < 0 {
            continue;
        }
        if (0..6).any(|e| neighbor_index(i, e, w, h).is_some_and(|b| id[b] != id[i])) {
            edge[i] = 0;
            queue.push(i);
        }
    }
    let mut q = 0;
    while q < queue.len() {
        let a = queue[q];
        q += 1;
        for e in 0..6 {
            if let Some(b) = neighbor_index(a, e, w, h)
                && id[b] == id[a]
                && edge[b] < 0
            {
                edge[b] = EDGE_CAP.min(edge[a] + 1);
                queue.push(b);
            }
        }
    }
    for i in 0..n {
        if id[i] >= 0 && edge[i] < 0 {
            edge[i] = EDGE_CAP;
        }
    }
    Regions {
        id,
        edge,
        kind,
        size,
        tiles,
    }
}
