use super::*;
use std::path::Path;
use image::Frame;
pub struct Library(pub Arc<Services>,pub bool);
impl Global for Library {}

/// The key includes the decode size. Full-size game art is never retained for a 24-pixel badge.
pub struct Artwork;
impl Asset for Artwork {
    type Source=(String,u32);
    type Output=Option<Arc<RenderImage>>;
    fn load((url,edge):Self::Source,cx:&mut App)->impl Future<Output=Self::Output>+Send+'static {
        let Library(api,offline)=cx.global::<Library>();
        let api=api.clone();let offline=*offline;
        let task=tokio::spawn(async move{
            if offline || url.is_empty(){return None}
            static LIMIT:tokio::sync::Semaphore=tokio::sync::Semaphore::const_new(5);
            let _permit=LIMIT.acquire().await.ok()?;
            let path=api.ctx.image_cache().get_path(&url).await.ok()?;
            tokio::task::spawn_blocking(move||decode(&path,edge,false)).await.ok().flatten()
        });
        async move{task.await.ok().flatten()}
    }
}
pub fn decode(path:&Path,edge:u32,blur:bool)->Option<Arc<RenderImage>>{
    let mut reader=image::ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let mut limits=image::Limits::default();
    limits.max_image_width=Some(8192); limits.max_image_height=Some(8192);
    limits.max_alloc=Some(128*1024*1024);reader.limits(limits);
    let mut source=reader.decode().ok()?;
    if source.width().max(source.height())>edge{source=source.thumbnail(edge,edge)}
    if blur{source=source.blur(6.)}
    Some(frame(source.into_rgba8()))
}
pub fn frame(mut pixels:image::RgbaImage)->Arc<RenderImage>{
    for p in pixels.chunks_exact_mut(4){p.swap(0,2)}
    Arc::new(RenderImage::new(vec![Frame::new(pixels)]))
}
pub fn remote(url:&str,n:f32,w:&mut Window,cx:&mut App)->Div {
    let mut item=center().size(px(n)).flex_none().overflow_hidden();
    if !url.is_empty() && let Some(Some(frame))=w.use_asset::<Artwork>(&(url.to_owned(),(n*2.).ceil() as u32),cx){
        item=item.child(picture(frame,n));
    }
    item
}
