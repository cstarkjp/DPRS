//! Documentation of Domany Kinzel models
//!
//!
mod traits;
pub use traits::GrowthModel;

// mod model_bedload_a_2d;

mod slipping_2d;

#[cfg(test)]
mod tests;

// pub use model_bedload_a_2d::ModelBedloadA2D;

pub use slipping_2d::{Cell2D, CellNbrhood2D, Lattice2D, RowIterator2D};
