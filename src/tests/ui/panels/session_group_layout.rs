use super::*;

#[test]
fn auto_row_counts_matches_expected_grid_shapes() {
    assert_eq!(auto_row_counts(0), Vec::<usize>::new());
    assert_eq!(auto_row_counts(1), vec![1]);
    assert_eq!(auto_row_counts(2), vec![2]);
    assert_eq!(auto_row_counts(3), vec![1, 2]);
    assert_eq!(auto_row_counts(4), vec![2, 2]);
    assert_eq!(auto_row_counts(5), vec![3, 2]);
    assert_eq!(auto_row_counts(6), vec![3, 3]);
    assert_eq!(auto_row_counts(7), vec![3, 3, 1]);
    assert_eq!(auto_row_counts(9), vec![3, 3, 3]);
}
