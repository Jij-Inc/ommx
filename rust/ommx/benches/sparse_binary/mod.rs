use ommx::{coeff, linear, Constraint, DecisionVariable, Function, Instance, Sense};

/// A binary ring with 10,000 active rows and 20,000 nonzeros.
/// Each adjacent pair contributes one sum and one difference inequality.
pub fn instance() -> Instance {
    const N: u64 = 5_000;
    Instance::new(
        Sense::Minimize,
        Function::from(linear!(0)),
        (0..N)
            .map(|i| (i.into(), DecisionVariable::binary()))
            .collect(),
        (0..2 * N)
            .map(|row| {
                let i = row / 2;
                let j = (i + 1) % N;
                let f = if row % 2 == 0 {
                    ((linear!(i) + linear!(j)).unwrap() + coeff!(-1.0)).unwrap()
                } else {
                    (linear!(i) - linear!(j)).unwrap()
                };
                (row.into(), Constraint::less_than_or_equal_to_zero(f.into()))
            })
            .collect(),
    )
    .unwrap()
}
