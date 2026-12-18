//! Folding of layers that make the block too tall.
//!
//! The layering puts every box of a rank into one layer, drawn as one
//! column. A level whose boxes mostly share a rank (a package with many
//! children that all talk to one hub) becomes a very tall column and wastes
//! the width. A layer is split in two neighbouring layers: no edge joins two
//! boxes of the same layer, so every edge still points forward whatever box
//! goes to which half.

/// Splits the tallest layers until the block is no taller than its length
/// divided by `aspect` (or nothing is left to split). `prim`/`sec` are the
/// extents of every box along and across the layers, `gap` the distance
/// between boxes of a layer and between layers. Returns dense layer numbers.
pub(super) fn fold_layers(
    layer: &[usize],
    prim: &[f64],
    sec: &[f64],
    order: &[f64],
    aspect: f64,
    gap: f64,
) -> Vec<usize> {
    let n = layer.len();
    let count = layer.iter().copied().max().map_or(0, |m| m + 1);
    // Boxes of every layer, in the order they should alternate.
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); count];
    for v in 0..n {
        members[layer[v]].push(v);
    }
    for list in &mut members {
        list.sort_by(|a, b| order[*a].total_cmp(&order[*b]).then(a.cmp(b)));
    }
    // Every entry is a final layer: a list of boxes.
    let mut columns: Vec<Vec<usize>> = Vec::new();
    for list in members {
        if !list.is_empty() {
            columns.push(list);
        }
    }
    let height = |c: &[usize]| -> f64 {
        c.iter().map(|v| sec[*v]).sum::<f64>() + gap * c.len().saturating_sub(1) as f64
    };
    let width = |c: &[usize]| -> f64 { c.iter().map(|v| prim[*v]).fold(0.0, f64::max) };
    for _ in 0..n {
        let length: f64 = columns.iter().map(|c| width(c)).sum::<f64>()
            + gap * 2.0 * columns.len().saturating_sub(1) as f64;
        let Some((tall, h)) = columns
            .iter()
            .enumerate()
            .map(|(i, c)| (i, height(c)))
            .filter(|(i, _)| columns[*i].len() > 1)
            .max_by(|a, b| a.1.total_cmp(&b.1))
        else {
            break;
        };
        if h <= length / aspect {
            break;
        }
        let list = std::mem::take(&mut columns[tall]);
        let pick = |parity: usize| -> Vec<usize> {
            list.iter()
                .enumerate()
                .filter(|(i, _)| i % 2 == parity)
                .map(|(_, v)| *v)
                .collect()
        };
        columns[tall] = pick(0);
        columns.insert(tall + 1, pick(1));
    }
    let mut out = vec![0; n];
    for (l, c) in columns.iter().enumerate() {
        for v in c {
            out[*v] = l;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tall_layer_is_split_and_order_kept() {
        // One layer of six boxes next to a single box of the previous layer.
        let layer = [0, 1, 1, 1, 1, 1, 1];
        let prim = [100.0; 7];
        let sec = [50.0; 7];
        let order: Vec<f64> = (0..7).map(f64::from).collect();
        let out = fold_layers(&layer, &prim, &sec, &order, 1.8, 20.0);
        assert_eq!(out[0], 0);
        assert!(out.iter().max().copied().unwrap() > 1);
        assert!(out[1..].iter().all(|l| *l >= 1));
    }

    #[test]
    fn wide_enough_block_is_untouched() {
        let layer = [0, 1, 2];
        let out = fold_layers(&layer, &[100.0; 3], &[50.0; 3], &[0.0; 3], 1.8, 20.0);
        assert_eq!(out, vec![0, 1, 2]);
    }
}
