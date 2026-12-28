//! How much of a gust each place on a farm shows (crops.wgsl): a mask beside the stored paint, painted with it.
use super::gpu::{self, Picture};
use super::pages::{GRID, PAGE};
use wgpu::{
    BindGroup, BindGroupLayout, BindingResource, Device, Texture, TextureFormat, TextureUsages,
};

pub const FORMAT: TextureFormat = TextureFormat::R8Unorm;
/// The page's level that the mask's first is as fine as. Half a page's size is fine enough, and a quarter of the memory.
pub const FIRST: u32 = 1;

pub struct Crops {
    pub layout: BindGroupLayout,
    pub sheet: Texture,
    pub store: Texture,
    pub group: BindGroup,
}

fn picture(d: &Device, label: &str, [w, h, deep]: [u32; 3], mips: u32) -> Texture {
    let picture = Picture {
        label,
        size: [w >> FIRST, h >> FIRST, deep],
        mips: mips - FIRST,
        samples: 1,
        format: FORMAT,
        usage: TextureUsages::TEXTURE_BINDING
            | TextureUsages::RENDER_ATTACHMENT
            | TextureUsages::COPY_SRC
            | TextureUsages::COPY_DST,
    };
    picture.make(d)
}

impl Crops {
    /// `sheet` is the size that pages are painted at, and `mips` how many levels a page has.
    pub fn new(d: &Device, sheet: [u32; 2], mips: u32) -> Self {
        let layout = gpu::layout(d, &[gpu::float(wgpu::TextureViewDimension::D2Array)]);
        let store = picture(d, "crops", [2, 2, 1], mips.min(2));
        Self {
            group: Self::bind(d, &layout, &store),
            sheet: picture(d, "crops sheet", [sheet[0], sheet[1], 1], mips),
            store,
            layout,
        }
    }

    fn bind(d: &Device, layout: &BindGroupLayout, store: &Texture) -> BindGroup {
        gpu::bind(
            d,
            layout,
            &[BindingResource::TextureView(&gpu::layers(store))],
        )
    }

    /// Make room for another map's pages.
    pub fn resize(&mut self, d: &Device, mips: u32) {
        self.store.destroy();
        let [across, down, deep] = GRID;
        self.store = picture(d, "crops", [across * PAGE, down * PAGE, deep], mips);
        self.group = Self::bind(d, &self.layout, &self.store);
    }
}
