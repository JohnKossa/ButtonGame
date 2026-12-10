
type Point = (i32, i32);
type LineSegment = (Point, Point); //start, end
type Square = (Point,u32); //center, side length

pub fn line_to_line_intersect(first: LineSegment, second: LineSegment) -> bool {
	//https://stackoverflow.com/questions/563198/how-do-you-detect-where-two-line-segments-intersect/565282#565282

	let cross = |a: (f32, f32), b: (f32, f32)| -> f32 {
		a.0 * b.1 - a.1 * b.0
	};
	let minus = |a: (f32, f32), b: (f32, f32)| -> (f32, f32) {
		(a.0 - b.0, a.1 - b.1)
	};
	let div = |a: (f32, f32), b: f32| -> (f32, f32) {
		(a.0 / b, a.1 / b)
	};
	let to_f32 = |a: (i32, i32)| -> (f32, f32) {
		(a.0 as f32, a.1 as f32)
	};
	let interval_of_intersection = (0.0, 1.0);
	let p:(f32, f32) = to_f32(first.0);
	let q:(f32, f32) = to_f32(second.0);
	let r:(f32, f32) = minus(to_f32(first.1), to_f32(first.0));
	let s:(f32, f32) = minus(to_f32(second.1), to_f32(second.0));

	let r_cross_s = cross(r, s);
	let q_minus_p = (q.0 - p.0, q.1 - p.1);
	let q_minus_p_cross_r = q_minus_p.0 * r.1 - q_minus_p.1 * r.0;

	//a zero-length segment is a point: it only touches the other segment if it lies on it
	if r == (0.0, 0.0) {
		return point_on_segment(first.0, second);
	}
	if s == (0.0, 0.0) {
		return point_on_segment(second.0, first);
	}

	if r_cross_s == 0.0 {
		if q_minus_p_cross_r == 0.0 {
			//collinear: only intersecting if the segments actually overlap
			bounding_boxes_overlap(first, second)
		} else {
			false //parallel
		}
	} else {
		let t = cross(q_minus_p, div(s, r_cross_s));
		let u = cross(q_minus_p, div(r, r_cross_s));
		//are intersecion coordinates in range?
		let t_in_range = interval_of_intersection.0 <= t && t <= interval_of_intersection.1;
		let u_in_range = interval_of_intersection.0 <= u && u <= interval_of_intersection.1;
		if t_in_range && u_in_range {
			true //intersecting
		} else {
			false //disjoint
		}
	}
}

fn bounding_boxes_overlap(first: LineSegment, second: LineSegment) -> bool {
	let (a, b) = first;
	let (c, d) = second;
	a.0.min(b.0) <= c.0.max(d.0) && c.0.min(d.0) <= a.0.max(b.0)
		&& a.1.min(b.1) <= c.1.max(d.1) && c.1.min(d.1) <= a.1.max(b.1)
}

fn point_on_segment(point: Point, segment: LineSegment) -> bool {
	let (a, b) = segment;
	let cross = (b.0 - a.0) as i64 * (point.1 - a.1) as i64 - (b.1 - a.1) as i64 * (point.0 - a.0) as i64;
	cross == 0 && bounding_boxes_overlap((point, point), segment)
}

pub fn line_to_square_intersect(line: LineSegment, square: Square) -> bool {
	let point_in_square = |point: (i32, i32), square: Square| -> bool {
		let (center, side) = square;
		let (x, y) = point;
		let (center_x, center_y) = center;
		let half_side = side as f32 / 2.0;
		if x >= (center_x as f32 - half_side) as i32 && x <= (center_x as f32 + half_side) as i32 && y >= (center_y as f32 - half_side) as i32 && y <= (center_y as f32 + half_side) as i32 {
			true
		} else {
			false
		}
	};
	let square_left_side = |square: Square| -> LineSegment {
		let (center, side) = square;
		let (center_x, center_y) = center;
		let half_side = side as f32 / 2.0;
		((center_x - half_side as i32, center_y - half_side as i32), (center_x - half_side as i32, center_y + half_side as i32))
	};
	let square_top_side = |square: Square| -> LineSegment {
		let (center, side) = square;
		let (center_x, center_y) = center;
		let half_side = side as f32 / 2.0;
		((center_x - half_side as i32, center_y - half_side as i32), (center_x + half_side as i32, center_y - half_side as i32))
	};
	let square_right_side = |square: Square| -> LineSegment {
		let (center, side) = square;
		let (center_x, center_y) = center;
		let half_side = side as f32 / 2.0;
		((center_x + half_side as i32, center_y - half_side as i32), (center_x + half_side as i32, center_y + half_side as i32))
	};
	let square_bottom_side = |square: Square| -> LineSegment {
		let (center, side) = square;
		let (center_x, center_y) = center;
		let half_side = side as f32 / 2.0;
		((center_x - half_side as i32, center_y + half_side as i32), (center_x + half_side as i32, center_y + half_side as i32))
	};
	//if either endpoint of the line is inside the square, true
	if point_in_square(line.0, square) || point_in_square(line.1, square){
		return true;
	}
	//if both points are left of the square's left side, false
	if line.0.0 < square.0 .0 - square.1 as i32 / 2 && line.1.0 < square.0 .0 - square.1 as i32 / 2{
		return false;
	}
	//if both points are right of the square's right side, false
	if line.0.0 > square.0 .0 + square.1 as i32 / 2 && line.1.0 > square.0 .0 + square.1 as i32 / 2{
		return false;
	}
	//if both points are above the square's top side, false
	if line.0.1 < square.0 .1 - square.1 as i32 / 2 && line.1.1 < square.0 .1 - square.1 as i32 / 2{
		return false;
	}
	//if both points are below the square's bottom side, false
	if line.0.1 > square.0 .1 + square.1 as i32 / 2 && line.1.1 > square.0 .1 + square.1 as i32 / 2{
		return false;
	}
	//if the line intersects any of the square's sides, true
	if line_to_line_intersect(line, square_left_side(square)){
		return true;
	}
	if line_to_line_intersect(line, square_top_side(square)){
		return true;
	}
	if line_to_line_intersect(line, square_right_side(square)){
		return true;
	}
	if line_to_line_intersect(line, square_bottom_side(square)){
		return true;
	}
	false
}


#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn crossing_segments_intersect(){
		assert!(line_to_line_intersect(((0, 0), (10, 10)), ((0, 10), (10, 0))));
	}

	#[test]
	fn touching_an_endpoint_counts(){
		assert!(line_to_line_intersect(((0, 0), (10, 10)), ((10, 10), (20, 0))));
	}

	#[test]
	fn separate_segments_do_not_intersect(){
		assert!(!line_to_line_intersect(((0, 0), (10, 0)), ((0, 5), (10, 5))));
		assert!(!line_to_line_intersect(((0, 0), (10, 10)), ((20, 0), (30, -10))));
	}

	#[test]
	fn collinear_segments_only_intersect_when_they_overlap(){
		assert!(line_to_line_intersect(((0, 0), (10, 0)), ((5, 0), (20, 0))));
		assert!(!line_to_line_intersect(((0, 0), (10, 0)), ((20, 0), (30, 0))), "same line, no overlap");
	}

	#[test]
	fn a_point_only_intersects_a_segment_it_lies_on(){
		assert!(!line_to_line_intersect(((3, 3), (3, 3)), ((100, 0), (100, 50))), "a point far from the wall");
		assert!(line_to_line_intersect(((100, 20), (100, 20)), ((100, 0), (100, 50))));
		assert!(!line_to_line_intersect(((0, 0), (10, 0)), ((5, 5), (5, 5))));
	}
}
