/*!

This provides a *slipping* 2D lattice pair (uncompressed and stressed), with neighborhood and row iterators,
for use in various simulations, with the cell supporting two



 The 3-by-3 neighbourhood around a cell for some (x,y), with slip between the rows

 Given the row has `n_x` elements, the slip can be represented as a real number in the range `(0.0, n_x]`
 This real number can be represented by an integer `s_i` and a fraction `s_f`, with `0<=s_i<n_x`.

 ```code
 +-------+-------+-------+-------+-------+
 |       | Bit 0 | Bit 1 | Bit 2 |       |
 |       |       | x-s_i |       |       |
 |       |       |  y-1  |       |       |
 |       |       |       |       |       |
 +-------+-------+-------+-------+-------+
  |       | Bit 3 | Bit 4 | Bit 5 |       |
  |       |       |   x   |       |       |
  |       |       |   y   |       |       |
  |       |       |       |       |       |
  +-------+-------+-------+-------+-------+
   |       | Bit 6 | Bit 7 | Bit 8 |       |
   |       |       | x+s_i |       |       |
   |       |       |  y+1  |       |       |
   |       |       |       |       |       |
   +-------+-------+-------+-------+-------+
 ```

A neighborhood is a 9-entry Cell2D array; it has entry 0 containing the state of (x-s_i-1, y-1)

Particularly the neighborhood is 9 cells; cell 4 is the center cell.

* Cell 0 has *no* border overlap with the center cell
* Cell 1 has a border overlap of `(1.0-s_f)` with the center cell
* Cell 2 has a border overlap of `s_f` with the center cell
* Cell 3 has a border overlap of `1` with the center cell (it is the cell to the left on the row)
* Cell 5 has a border overlap of `1` with the center cell (it is the cell to the right on the row)
* Cell 6 has a border overlap of `s_f` with the center cell
* Cell 7 has a border overlap of `(1.0-s_f)` with the center cell
* Cell 8 has *no* border overlap with the center cell

 The lattice must be 'Y-major' and 'X-minor' - that is lattice[n+1] has an X
 coordinate of x+1 compared to lattice[n] with x as its X coordinate (unless
 it hits the end of a row); successive rows have a larger step (i.e. adding
 one to the y coordinate has a larger change on the offset into the lattice)

 The neighborhood is designed to provide a fast method to move +1 in the X direction of
 the lattice, to work with the parallel iterator that gives a thread a
 contiguous region of data to fill; hence moving x+1 through the lattice
 requires the neighborhood to move 6 elements and fill 3 new elements from
 the new x+1 region

More precisely, with a slip of 2.0, at (4,3) the X and border fractions are:

```code
+---+---+---+
| 1 | 2 | 3 |
|.0 | 1 |.0 |
+---+---+---+
| 3 | 4 | 5 |
| 1 | 0 | 1 |
+---+---+---+
| 5 | 6 | 7 |
|.0 | 1 |.0 |
+---+---+---+
 ```

With a slip of 2.1, at (4,3) the X and border fractions are:

 ```code
 +---+---+---+
 | 1 | 2 | 3 |
 |.1 |.9 |.0 |
 +---+---+---+
 | 3 | 4 | 5 |
 | 1 | 0 | 1 |
 +---+---+---+
 | 5 | 6 | 7 |
 |.0 |.9 |.1 |
 +---+---+---+
  ```

 */
use std::fmt::Write;

use rand::{Rng, RngExt};
use rayon::prelude::*;

use super::GrowthModel;
use crate::{CellSpace, Parameters, Statistics};
use crate::{EvolvableLattice, InitialCondition};

/// The content of each cell in the lattice, indicating whether that cell is uncompressed, stressed, both, neither etc; it is 'slipping'
///  if it is stressed *AND* uncompressed
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Cell2D(u8);

impl std::fmt::Display for Cell2D {
    fn fmt(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fmt.write_char(self.as_char())
    }
}

impl Cell2D {
    pub const STRESSED: Self = Self(1);
    pub const UNCOMPRESSED: Self = Self(2);
    pub const SLIDING: Self = Self(3);

    pub fn as_char(self) -> char {
        if self.is_sliding() {
            '▣'
        } else if self.is_stressed() {
            '▪'
        } else if self.is_uncompressed() {
            '▢'
        } else {
            '.'
        }
    }

    /// Return true if the cell is stressed
    pub fn is_stressed(self) -> bool {
        (self.0 & 1) != 0
    }

    /// Return true if the cell is uncompressed
    pub fn is_uncompressed(self) -> bool {
        (self.0 & 2) != 0
    }

    /// Return true if the cell is sliding
    pub fn is_sliding(self) -> bool {
        self.is_uncompressed() && self.is_stressed()
    }
}

impl std::convert::From<u8> for Cell2D {
    fn from(value: u8) -> Self {
        Self(value & 3)
    }
}

impl std::convert::From<bool> for Cell2D {
    fn from(value: bool) -> Cell2D {
        Cell2D(value.into())
    }
}

impl std::convert::From<Cell2D> for bool {
    fn from(value: Cell2D) -> bool {
        value.is_sliding()
    }
}

impl std::convert::From<Cell2D> for usize {
    fn from(value: Cell2D) -> usize {
        (value.0 & 1) as usize
    }
}

/// Implementation of CellSpace to let it be used for simulations
impl CellSpace for Cell2D {
    const N: usize = 2;
    type Nbrhood = CellNbrhood2D;
}

/// A neighborhood in 2D, accounting for the slip between rows
///
/// Elements 0, 1 and 2 correspond to the row for y-1; 3, 4, and 5 for row y; 6, 7, 8 for row y+1
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct CellNbrhood2D {
    /// Bitmask of cells that are not empty
    cell_state: [Cell2D; 9],
}

impl std::fmt::Display for CellNbrhood2D {
    fn fmt(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for c in self.cell_state.iter() {
            fmt.write_char(c.as_char())?;
        }
        Ok(())
    }
}

impl CellNbrhood2D {
    /// Create a new neighborhood from a three-lattice row window (starting at (x-1,y-1)).
    pub fn new(lattice: &[Cell2D], n_x: usize, x: usize, y: usize, slip: f64) -> Self {
        let window_start = (y - 1) * n_x;
        let lattice_row = lattice.split_at(window_start).1;
        Self::of_cell_in_row(lattice_row, n_x, x, slip)
    }

    /// Create a new neighborhood from a three-lattice row window (starting at (0,y-1)).
    pub fn of_cell_in_row(lattice_row: &[Cell2D], n_x: usize, x: usize, slip: f64) -> Self {
        let x = x - 1;
        let mut s = Self::default();
        s.fill_slice::<0>(lattice_row, n_x, x, slip);
        s.fill_slice::<1>(lattice_row, n_x, x, slip);
        s.fill_slice::<2>(lattice_row, n_x, x, slip);
        s
    }

    /// Fill one of the three 'X' slices, given a 3-row lattice window (or more rows...)
    ///
    /// Should set cell_state the column `0/3/6 + X_OFS`.
    #[inline(always)]
    pub fn fill_slice<const X_OFS: usize>(
        &mut self,
        lattice_row: &[Cell2D],
        n_x: usize,
        x: usize,
        slip: f64,
    ) {
        debug_assert!(X_OFS < 3, "The Nbrhood2D has dimensions of 3 by 3");
        debug_assert!(slip >= 0.0, "Slip MUST NOT be negative");
        debug_assert!(
            lattice_row.len() >= 3 * n_x,
            "Must provide *three* rows of the lattice"
        );
        // fract is only correct if slip is zero or positive
        let s_i = slip.floor() as usize % n_x;
        let x = x + X_OFS;
        let x_of_y_m_1 = (x + n_x - s_i) % n_x;
        let x_of_y_p_1 = (x + s_i) % n_x;
        self.cell_state[X_OFS] = lattice_row[x_of_y_m_1];
        self.cell_state[X_OFS + 3] = lattice_row[x + n_x];
        self.cell_state[X_OFS + 6] = lattice_row[x_of_y_p_1 + 2 * n_x];
    }

    /// Shift the current neighborhood down by one 'X', and load the X=2 offset
    /// i.e., update the neighborhood to be that of the cell at (x,y)
    /// given the current neighborhood is at (x-1,y), given a 3-row lattice window (or more rows...)
    pub fn shift_slice(&mut self, lattice_row: &[Cell2D], n_x: usize, x: usize, slip: f64) {
        self.cell_state[0] = self.cell_state[1];
        self.cell_state[3] = self.cell_state[4];
        self.cell_state[6] = self.cell_state[7];

        self.cell_state[1] = self.cell_state[2];
        self.cell_state[4] = self.cell_state[5];
        self.cell_state[7] = self.cell_state[8];

        self.fill_slice::<2>(lattice_row, n_x, x, slip);
    }

    pub fn cells(&self) -> &[Cell2D] {
        &self.cell_state
    }

    pub fn total_stressed_nbrs_of_slip(&self, slip: f64) -> f64 {
        let s_f = slip.fract();
        let o_m_s_f = 1.0 - s_f;
        (self.cell_state[0].is_stressed() as u8 as f64) * s_f
            + (self.cell_state[1].is_stressed() as u8 as f64) * o_m_s_f
            + (self.cell_state[3].is_stressed() as u8 as f64)
            + (self.cell_state[5].is_stressed() as u8 as f64)
            + (self.cell_state[7].is_stressed() as u8 as f64) * o_m_s_f
            + (self.cell_state[8].is_stressed() as u8 as f64) * s_f
    }

    pub fn total_uncompressed_nbrs_of_slip(&self, slip: f64) -> f64 {
        let s_f = slip.fract();
        let o_m_s_f = 1.0 - s_f;
        (self.cell_state[0].is_uncompressed() as u8 as f64) * s_f
            + (self.cell_state[1].is_uncompressed() as u8 as f64) * o_m_s_f
            + (self.cell_state[3].is_uncompressed() as u8 as f64)
            + (self.cell_state[5].is_uncompressed() as u8 as f64)
            + (self.cell_state[7].is_uncompressed() as u8 as f64) * o_m_s_f
            + (self.cell_state[8].is_uncompressed() as u8 as f64) * s_f
    }
}

/// An iterator over a lattice centred on a cell (x,y), with a 'move X by +1' method
///
/// This provides a 'next' function that moves the RowIterator2D on by one in
/// the positive X direction; if the end of the row has been reached then it
/// returns false, otherwise it returns true.
///
/// The neighborhood of the current cell is provided by the 'nbrhood' method.
pub struct RowIterator2D<'a> {
    /// The 3-by-3 neighbourhood around a cell
    nbrhood: CellNbrhood2D,
    /// A windowed iterator over the 'X' row in the lattice, starting at the cell
    /// that is offset by (-1,-1), ending at (+1,+1)
    ///
    /// The size is therefore 3 in the X and 3 in the Y
    ///
    /// The 'next' function must move one along the 'X'; to achieve this from a
    /// 'windows' method on a slice that is of n_x by n_y with Y major, X
    /// minor, this just requires `windows(...)'
    row_iter: std::ops::Range<usize>,
    /// The window of rows (y-1, y, y+1)
    lattice_row: &'a [Cell2D],
    /// Size of the *lattice* in the x direction
    n_x: usize,
    /// Slip - must be zero or positive
    slip: f64,
}

impl<'a> RowIterator2D<'a> {
    /// Create a new 'X row iterator' which provides a neighborhood for (x,y), then (x+1,y), etc
    ///
    /// y should be in the range 1..n_y-2; the lattice must be the whole lattice (of size n_x*n_y)
    pub fn new(lattice: &'a [Cell2D], n_x: usize, y: usize, slip: f64) -> Option<Self> {
        debug_assert!(y >= 1, "Y must be in range 1..n_y-2");
        debug_assert!(
            (y + 2) * n_x <= lattice.len(),
            "Y must be in range 1..n_y-2"
        );

        let mut row_iter = (1..(n_x - 1)).into_iter();
        if let Some(x) = row_iter.next() {
            let window_start = (y - 1) * n_x;
            let lattice_row = lattice.split_at(window_start).1;
            let nbrhood = CellNbrhood2D::of_cell_in_row(lattice_row, n_x, x, slip);
            Some(Self {
                nbrhood,
                row_iter,
                lattice_row,
                n_x,
                slip,
            })
        } else {
            None
        }
    }

    /// Move the 'x' value on by one, by moving the neighborhood by a slice
    /// and capturing the new y-z slice of data
    pub fn next(&mut self) -> bool {
        if let Some(x) = self.row_iter.next() {
            self.nbrhood
                .shift_slice(self.lattice_row, self.n_x, x - 1, self.slip);
            true
        } else {
            false
        }
    }

    /// Borrow the neighborhood, so it may be iterated over or indexed into
    pub fn nbrhood(&self) -> &CellNbrhood2D {
        &self.nbrhood
    }
}

/// Model lattice in 2d.
///
/// Contains: grid size as width n_x and height n_y;
/// the boolean lattice (true=occupied) stored as a linear vector;
/// birth and survival rules as a set of constants.
#[derive(Clone, Debug)]
pub struct Lattice2D<GM: GrowthModel<Cell2D>> {
    /// The model that provides the cells and the mapping between
    /// 3x3 cell neighborhoods in one time step and the next.
    growth_model: GM,
    /// Lattice dimension x
    lattice_n_x: usize,
    /// Lattice dimension y
    lattice_n_y: usize,
    /// The current lattice
    lattice: Vec<Cell2D>,
    /// Simulation parameters, only a few of which are used
    parameters: Parameters,
    /// Iteration of the simulation
    ///
    /// The first update is performed with iteration==1
    iteration: usize,
    /// Current slip
    slip: f64,
}

impl<GM: GrowthModel<Cell2D>> std::fmt::Display for Lattice2D<GM> {
    fn fmt(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(
            fmt,
            "2d Lattice model of {} by {} iteration {}",
            self.lattice_n_x, self.lattice_n_y, self.iteration
        )?;
        for (y, l) in self.lattice.chunks_exact(self.lattice_n_x).enumerate() {
            let mut s = String::new();
            for c in l {
                s.push(c.as_char());
            }
            writeln!(fmt, "{y:3} : {s}")?;
        }
        Ok(())
    }
}

/// Lattice model methods.
impl<GM: GrowthModel<Cell2D>> Lattice2D<GM> {
    pub fn lattice_mut(&mut self) -> &mut [Cell2D] {
        &mut self.lattice
    }
    pub fn model_mut(&mut self) -> &mut GM {
        &mut self.growth_model
    }
    /// Compute the cell index of a given (x, y) coordinate.
    fn i_cell(&self, x: usize, y: usize) -> usize {
        x + self.lattice_n_x * y
    }

    /// Get a mutable reference to one of the rows of the lattice
    fn lattice_row_mut(&mut self, y: usize) -> &mut [Cell2D] {
        &mut self.lattice[(y * self.lattice_n_x)..((y + 1) * self.lattice_n_x)]
    }

    /// Enforce periodic edge topology for the y-axis, i.e., along the x edges.
    fn make_axis_periodic_y(&mut self, y_from: usize, y_to: usize) {
        let src_left = self.i_cell(0, y_from);
        let src = src_left..(src_left + self.lattice_n_x);
        let dst_left = self.i_cell(0, y_to);
        self.lattice.copy_within(src, dst_left);
    }

    /// Evolve the grid by one iteration using serial processing.
    pub fn next_iteration_serial<R: Rng>(&mut self, rng: &mut R) {
        self.iteration += 1;
        self.lattice = (0..self.n_cells())
            .map(|i_cell| {
                let (is_in_bounds, x, y) = self.is_in_bounds(i_cell);

                if is_in_bounds {
                    let nbrhood = self.cell_nbrhood(x, y);
                    self.growth_model
                        .update_state(self.iteration, rng, &nbrhood)
                } else {
                    Cell2D::default()
                }
            })
            .collect();
    }

    /// Cell values triple-tripled across (x-1:x+1, y-1:y+1).
    fn cell_nbrhood(&self, x: usize, y: usize) -> CellNbrhood2D {
        CellNbrhood2D::new(&self.lattice, self.lattice_n_x, x, y, self.slip)
    }

    /// Check (x,y) coordinate is within lattice bounds.
    fn is_in_bounds_xy(&self, x: usize, y: usize) -> bool {
        x > 0 && y > 0 && x < self.lattice_n_x - 1 && y < self.lattice_n_y - 1
    }

    /// Check cell index is within lattice bounds; return this test and (x, y).
    fn is_in_bounds(&self, i_cell: usize) -> (bool, usize, usize) {
        let x = i_cell % self.lattice_n_x;
        let y = i_cell / self.lattice_n_x;

        (self.is_in_bounds_xy(x, y), x, y)
    }

    /// Evolve the grid by one iteration using chunked parallel processing.
    pub fn next_iteration_parallel<R: Rng + Send>(&mut self, rngs: &mut [R]) {
        self.iteration += 1;
        let mut updated_lattice = vec![Cell2D::default(); self.lattice.len()];

        // This uses a composed iterator to update the individual layers in
        // multiple threads. The composition is:
        //
        //  * Split the *to-be-updated* lattice into rows, one per Y coordinate (so each is of size n_x)
        //
        //  *  - handling each in a *different* work item, so potentially a different thread
        //
        //  * Prefix that with the y coordinate ('enumerate')
        //
        //  * For each Y-coordinate and layer, take one of the `rngs` supplied
        //
        //  * Ignore the first layer (which is Y=0)
        //
        //  * Ignore the last layer (by taking only n_y-2 layers)
        //
        //  * For each Y-coordinate, row and RNG, fill in the updated row in the lattice
        let n_rows = self.lattice_n_y - 2;
        updated_lattice
            .par_chunks_mut(self.lattice_n_x)
            .enumerate()
            .zip(rngs)
            .skip(1)
            .take(n_rows)
            .for_each(|((y, row), rng)| self.update_row(rng, y, row));

        // Only replace the lattice with the updated version once all the rows
        // have been updated.
        self.lattice = updated_lattice;
    }

    /// Update a row of cells.
    ///
    /// This zips across the row using windows onto the lattice for the cells
    /// in the row above, those in this row, and those in the row below.
    ///
    /// By using iterators we can guarantee safe access without (unnecessary)
    /// range checks.
    pub fn update_row<R: Rng>(&self, rng: &mut R, y: usize, row: &mut [Cell2D]) {
        let row_span = self.lattice_n_x - 2;

        let Some(mut lattice_row) =
            RowIterator2D::new(&self.lattice, self.lattice_n_x, y, self.slip)
        else {
            return;
        };

        for cell in row.iter_mut().take(row_span) {
            *cell = self
                .growth_model
                .update_state(self.iteration, rng, lattice_row.nbrhood());
            if !lattice_row.next() {
                break;
            }
        }
    }
}

impl<GM: GrowthModel<Cell2D>> EvolvableLattice<Cell2D> for Lattice2D<GM> {
    fn create_from_parameters(parameters: &Parameters) -> Result<Self, ()> {
        Ok(Self {
            growth_model: GM::create_from_parameters(parameters)?,
            lattice_n_x: parameters.lattice_n_x(),
            lattice_n_y: parameters.lattice_n_y(),
            lattice: vec![Cell2D::default(); parameters.lattice_n_x() * parameters.lattice_n_y()],
            parameters: parameters.clone(),
            iteration: 0,
            slip: 0.0,
        })
    }

    /// Count the total number of cells in the grid.
    fn n_cells(&self) -> usize {
        self.lattice_n_x * self.lattice_n_y
    }

    fn lattice(&self) -> &[Cell2D] {
        &self.lattice
    }

    fn statistics(&self, statistics: &mut Statistics) {
        // TODO: compute centroid and measure moment from there
        let total: usize = self
            .lattice()
            .iter()
            .map(|s| {
                let occupancy: usize = (*s).into();
                occupancy
            })
            .sum();
        let mass = total as f64;
        // Don't bother computing the mean radius unless we're central seeding
        let moment = match self.parameters.initial_condition {
            InitialCondition::CentralCell => (0..self.lattice_n_y)
                .flat_map(|j| {
                    (0..self.lattice_n_x).map(move |i| {
                        let x = (i as i64) - (self.lattice_n_x as i64) / 2;
                        let y = (j as i64) - (self.lattice_n_y as i64) / 2;
                        let ij = self.i_cell(i, j);
                        let occupancy: usize = self.lattice[ij].into();
                        let l_sqrd = (x * x + y * y) as f64;
                        (occupancy as f64) * l_sqrd.sqrt()
                    })
                })
                .sum::<f64>(),
            _ => 0.,
        };
        let mean_rho = mass / (self.n_cells() as f64);
        let mean_radius = moment / mass;

        statistics.mass = mass as f32;
        statistics.mean_rho = mean_rho as f32;
        statistics.mean_radius = mean_radius as f32;
        statistics.time = (statistics.iteration as f32) / 2.;
    }

    fn iteration(&self) -> usize {
        self.iteration
    }

    /// Get the number of RNG required for parallel simulation
    ///
    /// For a 2D lattice, one thread is used for each 'X' row, and
    /// there are lattice_n_y of those; one RNG per thread
    fn num_parallel_rngs(&self) -> usize {
        self.lattice_n_y
    }

    /// Generate a randomized grid with cell values of 0 or 1 sampled
    /// from a de-facto Bernoulli distribution.
    fn create_randomized_lattice<R: Rng>(&mut self, rng: &mut R) {
        self.lattice = (0..self.n_cells())
            .map(|_| self.randomize_state(rng, self.parameters.p_initial))
            .collect();
    }

    /// Sample Bernoulli distribution with probability p to randomize cell state.
    fn randomize_state<R: Rng>(&self, rng: &mut R, p: f64) -> Cell2D {
        rng.random_bool(p).into()
    }

    /// Seed the simulation by occupying the central cell at t=0.
    fn create_central_cell_seeded_lattice(&mut self) {
        self.lattice = vec![Cell2D::default(); self.n_cells()];
        let i = self.i_cell(self.lattice_n_x / 2, self.lattice_n_y / 2);
        self.lattice[i] = Cell2D::SLIDING;
    }

    /// Seed the simulation by occupying the edge-central (x=1) cell at t=0.
    fn create_edge_cell_seeded_lattice(&mut self) {
        self.lattice = vec![Cell2D::default(); self.n_cells()];
        let i = self.i_cell(1, self.lattice_n_y / 2);
        self.lattice[i] = Cell2D::SLIDING;
    }

    /// Enforce edge topology specifications.
    fn apply_axial_topologies(&mut self) {
        // Apply x_axis termini topology
        if self.parameters.topology_x.is_periodic() {
            let n_x = self.lattice_n_x;
            for row in self.lattice.chunks_exact_mut(n_x) {
                row[0] = row[n_x - 2];
                row[n_x - 1] = row[1];
            }
        }

        // Apply y_axis termini topology
        if self.parameters.topology_y.is_periodic() {
            let n_y = self.lattice_n_y;
            self.make_axis_periodic_y(n_y - 2, 0);
            self.make_axis_periodic_y(1, n_y - 1);
        }
    }

    /// Enforce edge boundary conditions.
    fn apply_boundary_conditions(&mut self) {
        // Apply left y-edge b.c.
        if self.parameters.bcs_x.0.is_pinned() {
            for row in self.lattice.chunks_exact_mut(self.lattice_n_x) {
                row[0] = Cell2D::default(); // self.parameters.bc_values_x.0;
            }
        }

        // Apply right y-edge b.c.
        if self.parameters.bcs_x.1.is_pinned() {
            for row in self.lattice.chunks_exact_mut(self.lattice_n_x) {
                row[self.lattice_n_x - 1] = Cell2D::default(); // self.parameters.bc_values_x.1;
            }
        }

        // Apply bottom x-edge b.c.
        if self.parameters.bcs_y.0.is_pinned() {
            let v = self.parameters.bc_values_y.0;
            let v = Cell2D::default();
            self.lattice_row_mut(0).fill(v);
        }

        // Apply top x-edge b.c.
        if self.parameters.bcs_y.1.is_pinned() {
            let v = self.parameters.bc_values_y.1;
            let v = Cell2D::default();
            self.lattice_row_mut(self.lattice_n_y - 1).fill(v);
        }
    }

    fn iterate_once_serial<R: Rng>(&mut self, rng: &mut R) {
        self.next_iteration_serial(rng);
    }

    fn iterate_once_parallel<R: Rng + Send>(&mut self, rngs: &mut [R]) {
        self.next_iteration_parallel(rngs);
    }
}
