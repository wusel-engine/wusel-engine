// SPDX-License-Identifier: GPL-3.0-or-later

//! What is drawn at only some nodes of a land: seams between grounds, roads, waves. The land itself
//! is drawn from a small texture, one instance for each node in the window. Asked in the same way,
//! every node would send the corners of all seams and roads it could have, and seen from far away
//! that is a quarter of a million nodes, most of them with neither. So these are listed.

use std::ops::Range;

/// All of one kind in the window, each as a number: that of its node, counted by rows, times how
/// many a node can have, and which of these it is.
pub struct Parts {
    /// Its bits in what is known of a node, see [`list`].
    bits: Range<u32>,
    all: Vec<u32>,
    buffer: wgpu::Buffer,
}

/// The vertex buffer of a pipeline that draws them: the number is at location 0.
pub const LAYOUT: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 4,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![0 => Uint32],
};

impl Parts {
    pub fn new(device: &wgpu::Device, bits: Range<u32>) -> Self {
        Self { bits, all: Vec::new(), buffer: new_buffer(device, 256) }
    }

    /// Before the render pass.
    pub fn send(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.all.len() as u64 * 4 > self.buffer.size() {
            self.buffer = new_buffer(device, self.all.len().next_power_of_two());
        }
        queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&self.all));
    }

    /// With the bind groups set.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, pipeline: &wgpu::RenderPipeline, vertices: u32) {
        if !self.all.is_empty() {
            pass.set_pipeline(pipeline);
            pass.set_vertex_buffer(0, self.buffer.slice(..));
            pass.draw(0..vertices, 0..self.all.len() as u32);
        }
    }
}

fn new_buffer(device: &wgpu::Device, parts: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("seams and roads"),
        size: parts as u64 * 4,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// Makes the lists for a window of `columns` nodes in each of its `rows`: the node on the map each
/// row begins with, as column and row. `known`: a bit for each part that a node of the map has,
/// `width` nodes in a row.
pub fn list(lists: &mut [Parts], known: &[u16], width: usize, columns: u32, rows: impl Iterator<Item = (usize, usize)>) {
    lists.iter_mut().for_each(|l| l.all.clear());
    numbers(known, width, columns, rows, |number, parts| {
        for l in &mut *lists {
            let each = l.bits.len() as u32;
            let own = u32::from(parts) >> l.bits.start;
            l.all.extend((0..each).filter(|i| own >> i & 1 == 1).map(|i| number * each + i));
        }
    });
}

/// The nodes in a window that have any parts, by their number in it.
fn numbers(known: &[u16], width: usize, columns: u32, rows: impl Iterator<Item = (usize, usize)>, mut found: impl FnMut(u32, u16)) {
    for (n, (first, row)) in (0..).zip(rows) {
        let row = &known[row * width..][..width];
        let mut at = first;
        for x in 0..columns {
            if row[at] != 0 {
                found(n * columns + x, row[at]);
            }
            at = if at + 1 == width { 0 } else { at + 1 };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_node_is_found_as_often_as_it_is_seen() {
        // Four by three nodes; the window begins at the third column and goes on beyond the edges.
        let mut known = [0; 12];
        (known[1], known[4 + 2]) = (0b10, 0b101);
        let mut found = Vec::new();
        numbers(&known, 4, 6, [(2, 0), (2, 1), (3, 2), (2, 0)].into_iter(), |n, parts| found.push((n, parts)));
        assert_eq!(found, [(3, 0b10), (6, 0b101), (10, 0b101), (21, 0b10)]);
    }
}
