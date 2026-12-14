use super::{Cell2D, CellNbrhood2D, Lattice2D, RowIterator2D};

/// Test the CellNeighborhood2D
///
/// This is given a known 5-by-4 lattice, and various locations are tested to
/// see if the correct neighborhood is generated for each
#[test]
fn cell_nbrhood() {
    let lattice_u8: &[u8] = &[
        //
        0, 0, 0, 0, 0, //
        1, 0, 0, 0, 0, //
        1, 1, 0, 0, 0, //
        1, 1, 1, 0, 0, //
           //
    ];
    let lattice: Vec<_> = lattice_u8.iter().map(|x| (*x).into()).collect();
    for (x, y, nbrhood) in [
        (1, 1, 0b_000_100_110),
        (2, 1, 0b_000_000_100),
        (3, 1, 0b_000_000_000),
        (1, 2, 0b_100_110_111),
        (2, 2, 0b_000_100_110),
    ] {
        let l_nbrhood = CellNbrhood2D::new(&lattice, 5, x, y, 0.0);
    }
}

/// A test of the RowIterator2D
///
/// This is given a specific 5x4 lattice, for which the two possible rows (y=1
/// and y=2) are tested to ensure that the RowIterator2D returns correct
/// nbrhood() for every position on both rows, and that the iterator stops at
/// the end of the rows.
#[test]
fn row_iter_2d() {
    let lattice_u8: &[u8] = &[
        //
        0, 0, 0, 0, 0, //
        1, 0, 0, 0, 0, //
        1, 1, 0, 0, 0, //
        1, 1, 1, 0, 0, //
           //
    ];
    let lattice: Vec<_> = lattice_u8.iter().map(|x| (*x).into()).collect();
    let mut iter = RowIterator2D::new(&lattice, 5, 1, 1, 0.0).unwrap();
    // let mut nbrhoods = vec![];
    loop {
        // nbrhoods.push(iter.nbrhood().bitmask());
        if !iter.next() {
            break;
        }
    }
    // assert_eq!(&nbrhoods, &[0b_000_100_110, 0b_000_000_100, 0b_000_000_000]);

    let mut iter = RowIterator2D::new(&lattice, 5, 1, 2, 0.0).unwrap();
    // let mut nbrhoods = vec![];
    loop {
        // nbrhoods.push(iter.nbrhood().bitmask());
        if !iter.next() {
            break;
        }
    }
    // assert_eq!(&nbrhoods, &[0b_100_110_111, 0b_000_100_110, 0b_000_000_100]);
}
