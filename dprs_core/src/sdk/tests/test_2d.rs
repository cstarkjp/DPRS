use crate::{EvolvableLattice, Parameters, sdk::GrowthModel};

use super::{Cell2D, CellNbrhood2D, Lattice2D, RowIterator2D};

fn check_nbrhoods(lattice: &[Cell2D], slip: f64, x_y_nbrhoods: &[(usize, usize, usize)]) {
    // Test slip of 0.5
    for (x, y, nbrhood) in x_y_nbrhoods {
        let l_nbrhood = CellNbrhood2D::new(lattice, 5, *x, *y, slip);
        eprintln!("{slip}: {x},{y}: {l_nbrhood}");
        for (i, c) in l_nbrhood.cells().iter().enumerate() {
            let expected = ((nbrhood >> (8 - i)) & 1) != 0;
            assert_eq!(
                expected,
                c.is_stressed(),
                "Expected {i} of {x},{y} to have stressed=={expected}"
            );
        }
    }
}

/// Test the CellNeighborhood2D
///
/// This is given a known 5-by-4 lattice, and various locations are tested to
/// see if the correct neighborhood is generated for each
#[test]
fn cell_nbrhood() {
    //
    let lattice_u8: &[u8] = &[
        0, 0, 0, 0, 0, //
        1, 0, 0, 0, 0, //
        1, 1, 0, 0, 0, //
        1, 1, 1, 0, 0, //
    ];
    let lattice: Vec<_> = lattice_u8.iter().map(|x| (*x).into()).collect();
    check_nbrhoods(
        &lattice,
        0.0,
        &[
            (1, 1, 0b_000_100_110),
            (2, 1, 0b_000_000_100),
            (3, 1, 0b_000_000_000),
            (1, 2, 0b_100_110_111),
            (2, 2, 0b_000_100_110),
        ],
    );

    check_nbrhoods(
        &lattice,
        0.5,
        &[
            (1, 1, 0b_000_100_110),
            (2, 1, 0b_000_000_100),
            (3, 1, 0b_000_000_000),
            (1, 2, 0b_100_110_111),
            (2, 2, 0b_000_100_110),
        ],
    );

    check_nbrhoods(
        &lattice,
        1.1,
        &[
            (1, 1, 0b_000_100_100),
            (2, 1, 0b_000_000_000),
            (3, 1, 0b_000_000_001),
            (1, 2, 0b_010_110_110),
            (2, 2, 0b_100_100_100),
        ],
    );
}

/// Test the CellNeighborhood2D
///
/// This is given a known 5-by-4 lattice, and various locations are tested to
/// see if the correct neighborhood is generated for each
#[test]
fn smooth_slip() {
    let lattice_u8: &[u8] = &[
        0, 0, 0, 0, 0, //
        1, 0, 0, 2, 2, //
        3, 1, 0, 0, 0, //
        1, 3, 1, 2, 0, //
    ];
    for (x, y) in [(1, 1), (1, 2), (3, 1), (3, 2)] {
        let lattice: Vec<_> = lattice_u8.iter().map(|x| (*x).into()).collect();
        let d_slip = 20;
        let mut last_stressed: Option<f64> = None;
        let mut last_uncompressed: Option<f64> = None;
        for s in 0..100 {
            let slip_is_integral = (s % d_slip) == 0;
            let slip = (s as f64) / (d_slip as f64);
            let l_nbrhood = CellNbrhood2D::new(&lattice, 5, x, y, slip);
            let stressed = l_nbrhood.total_stressed_nbrs_of_slip(slip);
            let uncompressed = l_nbrhood.total_uncompressed_nbrs_of_slip(slip);
            eprintln!("{x} {y} {slip} {slip_is_integral} {stressed} {uncompressed}");
            if let Some(last_stressed) = last_stressed {
                assert!(
                    (last_stressed - stressed).abs() < (2.1 / d_slip as f64),
                    "Change in stressed must be <= 2*slip {last_stressed} {stressed}"
                );
            }
            if let Some(last_uncompressed) = last_uncompressed {
                assert!(
                    (last_uncompressed - uncompressed).abs() < (2.1 / d_slip as f64),
                    "Change in stressed must be <= 2*slip {last_uncompressed} {uncompressed}"
                );
            }
            last_stressed = Some(stressed);
            last_uncompressed = Some(uncompressed);
            if slip_is_integral {
                let u_stressed = (l_nbrhood.cells()[1].is_stressed() as usize)
                    + (l_nbrhood.cells()[3].is_stressed() as usize)
                    + (l_nbrhood.cells()[5].is_stressed() as usize)
                    + (l_nbrhood.cells()[7].is_stressed() as usize);
                assert!(
                    ((u_stressed as f64) - stressed).abs() < 0.1,
                    "Stressed for intergral slip must be of cell above, below, and left/right"
                );
            }
        }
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

    for slip in [0.0, 0.1, 0.2, 0.5, 1.0, 1.2, 2.0, 4.0, 8.0] {
        let lattice: Vec<_> = lattice_u8.iter().map(|x| (*x).into()).collect();
        let mut iter = RowIterator2D::new(&lattice, 5, 1, slip).unwrap();
        assert_eq!(iter.nbrhood(), &CellNbrhood2D::new(&lattice, 5, 1, 1, slip));
        assert!(iter.next());
        assert_eq!(iter.nbrhood(), &CellNbrhood2D::new(&lattice, 5, 2, 1, slip));
        assert!(iter.next());
        assert_eq!(iter.nbrhood(), &CellNbrhood2D::new(&lattice, 5, 3, 1, slip));
        assert!(!iter.next());

        let mut iter = RowIterator2D::new(&lattice, 5, 2, slip).unwrap();
        assert_eq!(iter.nbrhood(), &CellNbrhood2D::new(&lattice, 5, 1, 2, slip));
        assert!(iter.next());
        assert_eq!(iter.nbrhood(), &CellNbrhood2D::new(&lattice, 5, 2, 2, slip));
        assert!(iter.next());
        assert_eq!(iter.nbrhood(), &CellNbrhood2D::new(&lattice, 5, 3, 2, slip));
        assert!(!iter.next());
    }
}

#[derive(Debug)]
pub struct TestModel {
    p_1: f64,
    p_2: f64,
    slip: f64,
}
impl GrowthModel<Cell2D> for TestModel {
    fn create_from_parameters(parameters: &Parameters) -> Result<Self, ()> {
        let p_1 = parameters.p_1;
        let p_2 = parameters.p_2;
        let slip = 0.0;
        Ok(Self { p_1, p_2, slip })
    }
    // If cell is stressed then stay stressed with p_1
    // If >1 nbrs are stressed then become stressed with p_2
    // If fractional nbrs are stressed then become stressed with p_2*fract?
    fn update_state<R: rand::Rng>(
        &self,
        iteration: usize,
        rng: &mut R,
        nbrhood: &CellNbrhood2D,
    ) -> Cell2D {
        let slip = self.slip;
        let shall_be_stressed = {
            let uniform_variate: f64 = rng.random();
            let n_stressed = nbrhood.total_stressed_nbrs_of_slip(slip);
            let are_some_nbrs_occupied = n_stressed >= 1.0;
            let is_here_occupied = nbrhood.cells()[4].is_stressed();
            if is_here_occupied && (uniform_variate < self.p_1) {
                true
            } else if n_stressed >= 1.0 && (uniform_variate < self.p_2) {
                true
            } else if n_stressed > 0.0 && (uniform_variate < self.p_2 * n_stressed) {
                true
            } else {
                false
            }
        };
        if shall_be_stressed {
            Cell2D::STRESSED
        } else {
            Cell2D::default()
        }
    }
}

use rand::{RngExt, SeedableRng, rngs::ChaCha8Rng};

#[test]
fn test_lattice() {
    let mut parameters = Parameters::default();
    parameters.do_edge_buffering = true;
    parameters.topology_x = crate::Topology::Periodic;
    parameters.n_x = 80;
    parameters.n_y = 10;
    parameters.p_1 = 0.5;
    parameters.p_2 = 0.2;

    let mut lm = Lattice2D::<TestModel>::create_from_parameters(&parameters).unwrap();
    lm.lattice_mut()[440] = Cell2D::STRESSED;
    lm.apply_axial_topologies();
    lm.apply_boundary_conditions();
    println!("{lm}");
    let mut rng = ChaCha8Rng::seed_from_u64(parameters.random_seed as u64);
    lm.next_iteration_serial(&mut rng);
    lm.apply_axial_topologies();
    lm.apply_boundary_conditions();
    println!("{lm}");
    for _ in 0..1000 {
        lm.model_mut().slip += 0.01;
        lm.next_iteration_serial(&mut rng);
        lm.apply_axial_topologies();
        lm.apply_boundary_conditions();
    }
    println!("{lm}");
    assert!(false);
}
