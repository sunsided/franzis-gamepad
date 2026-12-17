//! Random levels, after retroui's Dungeon, from `amaze`'s fixed-size tools (no allocator).
//!
//! ```mermaid
//! flowchart LR
//!     maze["recursive backtracker + shortcuts"] --> ends["diameter: start and stairs"]
//!     ends --> gate["a bridge with the stairs behind it"]
//!     gate --> lever["farthest dead end before the gate"]
//!     gate --> key["farthest cell behind it"]
//!     lever --> level
//!     key --> level
//!     ends -->|stairs not a dead end| maze
//!     gate -->|no such bridge| maze
//! ```
//!
//! Gate and door sit on bridges, the only way between two parts of the maze, so there is no
//! way around them. With the stairs behind the gate and lever and key on either side of it,
//! every level is solvable, and only in that order.

use amaze::fixed::{
    FixedMaze, FixedRng, UNREACHED, add_shortcuts, bridges, diameter, distances,
    recursive_backtracker,
};

use super::{HEIGHT, Level, Spot, TEST, WALL_BYTES, WIDTH};

/// Cells per row: they sit on odd tile columns, with walls between and around them.
const COLUMNS: u8 = (WIDTH - 1) / 2;

/// Rows of cells.
const ROWS: u8 = (HEIGHT - 1) / 2;

/// Number of cells.
const CELLS: usize = COLUMNS as usize * ROWS as usize;

/// Bytes of the passage bits, and of the generator's scratch.
const MAZE_BYTES: usize = FixedMaze::bytes_needed(COLUMNS, ROWS);

/// Mazes to try before falling back to the hand-made level.
pub const ATTEMPTS: u8 = 32;

/// Bridges considered for the gate.
const CANDIDATES: usize = 8;

/// One try: a maze, then places for everything. Not every maze has them. Slow (a large part
/// of a second), so callers make one try per frame and keep the screen moving.
#[inline(never)]
pub fn attempt(rng: &mut impl FixedRng) -> Option<Level> {
    let mut bits = [0; MAZE_BYTES];
    let mut scratch = [0; MAZE_BYTES];
    let mut dist = [0; CELLS];
    let mut maze = FixedMaze::new(COLUMNS, ROWS, &mut bits)?;
    recursive_backtracker(&mut maze, rng, &mut scratch);
    add_shortcuts(&mut maze, rng, COLUMNS / 2, COLUMNS, &mut dist);

    // The stairs are at the end of the longest way, in a dead end behind the door.
    let (start, exit) = diameter(&maze, &mut dist);
    if maze.degree(exit) != 1 {
        return None;
    }
    let door = [maze.neighbours(exit).next()?, exit];

    let gate = pick_gate(&mut maze, &mut dist, start, exit, rng)?;
    let lever = farthest_on_side(&mut maze, &mut dist, gate, gate[0], [start, start], true)?;
    let key = farthest_on_side(&mut maze, &mut dist, gate, gate[1], [door[0], exit], false)?;

    let (lever_wall, stairs) = (end_wall(&maze, lever)?, end_wall(&maze, exit)?);
    // Back to back, lever and stairs would need the same wall.
    (lever_wall != stairs).then(|| Level {
        walls: walls(&maze),
        start: tile(start),
        lever: lever_wall,
        gate: between(gate),
        key: tile(key),
        door: between(door),
        stairs,
    })
}

/// A random bridge, big enough on both sides, with the start before it and the stairs
/// behind it. Returns its cells: before, then behind.
#[inline(never)]
fn pick_gate(
    maze: &mut FixedMaze,
    dist: &mut [u8; CELLS],
    start: u8,
    exit: u8,
    rng: &mut impl FixedRng,
) -> Option<[u8; 2]> {
    let least = maze.cell_count() / 6;
    let mut found = [(0, 0); CANDIDATES];
    let mut count = 0;
    bridges(maze, dist, |a, b, smaller| {
        if smaller >= least
            && let Some(slot) = found.get_mut(count)
        {
            *slot = (a, b);
            count += 1;
        }
    });

    let offset = usize::from(rng.next_u16()) % count.max(1);
    (0..count)
        .filter_map(|index| found.get((index + offset) % count))
        .find_map(|&(a, b)| {
            with_closed(maze, dist, [a, b], start);
            let reached = |cell: u8| dist.get(usize::from(cell)).is_some_and(|d| *d != UNREACHED);
            let side = if reached(a) { [a, b] } else { [b, a] };

            (!reached(exit)).then_some(side)
        })
}

/// The cell farthest from `from` on its side of the closed `gate`, other than the cells in
/// `skip`, and only among dead ends if `dead_end`. Not generic over a filter, so it is
/// compiled once: flash is short.
#[inline(never)]
fn farthest_on_side(
    maze: &mut FixedMaze,
    dist: &mut [u8; CELLS],
    gate: [u8; 2],
    from: u8,
    skip: [u8; 2],
    dead_end: bool,
) -> Option<u8> {
    with_closed(maze, dist, gate, from);
    let wanted = |cell: u8| !skip.contains(&cell) && (!dead_end || maze.degree(cell) == 1);

    (0..maze.cell_count())
        .zip(dist.iter())
        .filter(|&(cell, distance)| *distance != UNREACHED && wanted(cell))
        .max_by_key(|&(_, distance)| *distance)
        .map(|(cell, _)| cell)
}

/// Fills `dist` with the distances from `from` while the passage `gate` is closed, then
/// opens it again.
fn with_closed(maze: &mut FixedMaze, dist: &mut [u8; CELLS], [a, b]: [u8; 2], from: u8) {
    maze.close(a, b);
    distances(maze, from, dist);
    maze.open(a, b);
}

/// The wall bits of the tile grid: everything is wall but the cells and open passages.
#[inline(never)]
fn walls(maze: &FixedMaze) -> [u8; WALL_BYTES] {
    let mut level = Level {
        walls: [0xFF; WALL_BYTES],
        ..TEST
    };
    for cell in 0..maze.cell_count() {
        level.clear_wall(tile(cell));
        for next in maze.neighbours(cell) {
            level.clear_wall(between([cell, next]));
        }
    }

    level.walls
}

/// Tile of a cell.
const fn tile(cell: u8) -> Spot {
    (2 * (cell % COLUMNS) + 1, 2 * (cell / COLUMNS) + 1)
}

/// Tile between two neighbouring cells.
const fn between([a, b]: [u8; 2]) -> Spot {
    let ((ax, ay), (bx, by)) = (tile(a), tile(b));
    (ax.midpoint(bx), ay.midpoint(by))
}

/// The wall at the end of a dead end, opposite its only passage.
fn end_wall(maze: &FixedMaze, cell: u8) -> Option<Spot> {
    let neighbour = maze.neighbours(cell).next()?;
    let ((x, y), (from_x, from_y)) = (tile(cell), between([cell, neighbour]));

    Some(((2 * x).checked_sub(from_x)?, (2 * y).checked_sub(from_y)?))
}

const _: () = {
    assert!(
        COLUMNS == 8 && ROWS == 6,
        "the 17 × 13 tile grid holds 8 × 6 cells"
    );
    assert!(
        tile(9).0 == 3 && tile(9).1 == 3,
        "cell 9 is column 1, row 1"
    );
    assert!(
        between([0, 1]).0 == 2 && between([0, 8]).1 == 2,
        "passages lie between cells"
    );
};
