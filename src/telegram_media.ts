export type Attachment = {
  kind: "photo" | "video" | "audio" | "sticker" | "gif";
  size?: number;
  key?: string;
  spoiler?: boolean;
};
type Tile = { box: HTMLElement; cleanup: () => void };

async function playSticker(blob: Blob, host: HTMLElement) {
  const stream = blob.stream().pipeThrough(new DecompressionStream("gzip"));
  const reader = stream.getReader();
  const chunks = [];
  let size = 0;
  for (;;) {
    const {done,value} = await reader.read();
    if (done) break;
    if ((size += value.length) > 4*1024*1024) {
      await reader.cancel();
      throw Error("Sticker quá lớn");
    }
    chunks.push(value);
  }
  const data = JSON.parse(await new Blob(chunks).text());
  // TGS stickers are vector-only. Never load linked fonts or external assets.
  if (data.fonts || data.assets?.some((a:any) => a.p || a.u) || !Array.isArray(data.layers))
    throw Error("Sticker không hợp lệ");
  const {default:lottie} = await import("lottie-web/build/player/lottie_light");
  const animation = lottie.loadAnimation({container:host, renderer:"svg", animationData:data,
    loop: !matchMedia("(prefers-reduced-motion: reduce)").matches, autoplay:true});
  return () => animation.destroy();
}

export class ChatMedia {
  private videoUnload?: () => void;
  private tiles = new Map<string,Tile>();
  constructor(private request:(op:string, detail:object, progress?:(percent:number)=>void)=>Promise<any>,
    private observer:IntersectionObserver, private viewer:HTMLDialogElement,
    private diskPlayback = false) {}

  prune(clear=false) {
    for (const [key,tile] of this.tiles) {
      if (clear || !tile.box.isConnected) {
        this.observer.unobserve(tile.box);
        tile.cleanup();
        this.tiles.delete(key);
      }
    }
    if (clear) {
      this.videoUnload?.();
      this.videoUnload=undefined;
      this.viewer.replaceChildren();
    }
  }

  tile(item:Attachment, mid?:string, send?:()=>void, signal?:{ts:number;index:number}) {
    const key = mid ? "msg"+mid : "picker"+item.key;
    const existing = this.tiles.get(key);
    if (existing) {
      if (existing.box.dataset.wait || (this.diskPlayback && !item.spoiler && (item.kind === "photo" || item.kind === "sticker"))) this.observer.observe(existing.box);
      return existing.box;
    }
    const box = document.createElement("div");
    box.className = "tg-tile "+item.kind;
    const button = document.createElement("button");
    button.type = "button";
    box.append(button);
    const video = item.kind === "video";
    const audio = item.kind === "audio";
    const playback = this.diskPlayback && (video || audio);
    const limit = playback ? 4_000_000_000 / 1048576 : video ? 128 : item.kind === "photo" ? 20 : 2;
    const mb = (item.size || 0) / 1048576;
    button.textContent = mb > limit ? "Tệp vượt "+limit+" MB" : (video || audio) ?
      (audio ? "▶ Nghe tin thoại" : "▶ Xem video")+(mb ? " · "+mb.toFixed(1)+" MB" : "") : item.spoiler ? "Hiện nội dung" : "Đang tải…";
    const label=button.textContent;
    let disposed=false, url="", destroy: (()=>void)|undefined;
    let visible = true, loaded = false, released = false;
    const lazy = this.diskPlayback && !video && !audio && !item.spoiler;
    this.tiles.set(key,{box, cleanup(){
      disposed=true;
      destroy?.();
      box.querySelector<HTMLMediaElement>("video,audio")?.pause();
      if (url) URL.revokeObjectURL(url);
    }});
    if (mb > limit) { button.disabled=true; return box; }
    const load = async () => {
      if (disposed || button.disabled || loaded) return;
      released = false;
      delete box.dataset.wait;
      button.disabled=true;
      button.textContent="Đang tải…";
      try {
        if (playback) this.videoUnload?.();
        const result:Blob | {url:string; mime:string} = await this.request(signal?"signalMedia":"tgMedia",signal || {mid,key:item.key,play:playback,thumbnail:this.diskPlayback && (item.kind === "photo" || item.kind === "gif")}, percent => {
          if (!disposed) button.textContent = "Đang tải · " + percent + "%";
        });
        if (disposed || released) return;
        if (!(result instanceof Blob)) {
          if (!playback || !result.url.startsWith("tgplay://localhost/")) throw Error("Media không hợp lệ");
          this.videoUnload?.();
          const player = document.createElement(audio ? "audio" : "video");
          player.controls = true;
          player.preload = "metadata";
          if (player instanceof HTMLVideoElement) player.playsInline = true;
          player.src = result.url;
          player.onerror = () => {
            if (disposed) return;
            button.textContent = "Không phát được · Thử lại";
            box.replaceChildren(button);
          };
          box.replaceChildren(player);
          this.videoUnload = () => {
            player.pause();
            player.removeAttribute("src");
            player.load();
            if (!disposed) {
              button.textContent = label;
              box.replaceChildren(button);
            }
          };
          void player.play().catch(() => {});
          return;
        }
        const blob = result;
        if (blob.type === "application/x-tgsticker") {
          const player=document.createElement("span");
          destroy=await playSticker(blob,player);
          if (disposed || released) {destroy();return;}
          button.replaceChildren(player);
        } else {
          url=URL.createObjectURL(blob);
          if (blob.type.startsWith("video/")) {
            const clip=document.createElement("video");
            clip.controls=video;
            clip.loop=clip.muted=!video;
            clip.playsInline=true;
            clip.src=url;
            clip.onerror=()=>{
              if (disposed) return;
              const link=document.createElement("a");
              link.href=url;
              link.download="video."+blob.type.split("/")[1];
              link.textContent="Không phát được · Lưu tệp";
              box.replaceChildren(link);
            };
            if (video) {
              this.videoUnload?.();
              this.videoUnload=()=>{
                if (disposed) return;
                clip.onerror=null;
                clip.pause();
                clip.removeAttribute("src");
                clip.load();
                URL.revokeObjectURL(url);
                url="";
                loaded = false;
                button.textContent=label;
                box.replaceChildren(button);
              };
              box.replaceChildren(clip);
            }
            else button.replaceChildren(clip);
            void clip.play().catch(()=>{ if(video) clip.controls=true; });
          } else {
            const img=new Image();
            img.src=url;
            img.alt=item.kind==="photo"?"Ảnh đính kèm":"Sticker";
            await img.decode();
            if (disposed || released) return;
            button.replaceChildren(img);
            if(item.kind==="photo") {
              button.onclick=async()=>{
                const frame=document.createElement("div");
                frame.className="zt-frame";
                const display=img.cloneNode() as HTMLImageElement;
                display.alt="Ảnh đính kèm";
                frame.append(display);
                const dock=document.createElement("div");
                dock.className="zt-viewer-dock";
                let zoom=1, turn=0, fullUrl = "";
                const pct=document.createElement("button");
                pct.type="button";
                pct.className="zt-viewer-btn zt-viewer-pct";
                pct.title="Đặt lại kích thước 100%";
                pct.textContent="100%";
                const apply=()=>{
                  display.style.transform=`rotate(${turn}deg) scale(${zoom})`;
                  display.style.margin=zoom>1?`${(zoom-1)*38}vh ${(zoom-1)*42}vw`:"auto";
                  pct.textContent=Math.round(zoom*100)+"%";
                };
                const mk=(text:string,title:string,fn:()=>void,cls="")=>{
                  const b=document.createElement("button");
                  b.type="button";
                  b.className="zt-viewer-btn"+(cls?" "+cls:"");
                  b.textContent=text;
                  b.title=title;
                  b.onclick=e=>{e.stopPropagation();fn();};
                  return b;
                };
                const sep=document.createElement("i");
                sep.className="zt-viewer-sep";
                pct.onclick=e=>{e.stopPropagation();zoom=1;turn=0;apply();};
                dock.append(
                  mk("−","Thu nhỏ",()=>{zoom=Math.max(0.5,Math.round((zoom-0.25)*100)/100);apply();}),
                  pct,
                  mk("+","Phóng to",()=>{zoom=Math.min(4,Math.round((zoom+0.25)*100)/100);apply();}),
                  mk("↻","Xoay 90°",()=>{turn+=90;apply();}),
                  sep,
                  mk("Đóng","Đóng (Esc)",()=>this.viewer.close(),"close"),
                );
                frame.onclick=e=>{if(e.target===frame)this.viewer.close();};
                display.ondblclick=e=>{e.stopPropagation();zoom=zoom>1?1:2;apply();};
                this.viewer.classList.add("zt-album");
                this.viewer.replaceChildren(frame, dock);
                this.viewer.onclick=e=>{if(e.target===this.viewer)this.viewer.close();};
                this.viewer.onkeydown=e=>{
                  if(e.key==="+"||e.key==="="){zoom=Math.min(4,zoom+0.25);apply();}
                  else if(e.key==="-"){zoom=Math.max(0.5,zoom-0.25);apply();}
                  else if(e.key==="0"){zoom=1;turn=0;apply();}
                };
                this.viewer.onclose=()=>{
                  if (fullUrl) URL.revokeObjectURL(fullUrl);
                  this.viewer.classList.remove("zt-album");
                  this.viewer.onkeydown=null;
                  this.viewer.onclick=null;
                  this.viewer.replaceChildren();
                };
                this.viewer.showModal();
                if (!this.diskPlayback) return;
                try {
                  const full = await this.request("tgMedia",{mid,key:item.key});
                  if (!(full instanceof Blob) || !this.viewer.open || !this.viewer.contains(display)) return;
                  fullUrl = URL.createObjectURL(full);
                  display.src = fullUrl;
                } catch { /* Keep the thumbnail if the full image is unavailable. */ }
              };
            }
          }
        }
        loaded = true;
        if (item.kind==="sticker" || item.kind==="gif") {
          button.onclick=send || null;
          if (send) button.title="Gửi sticker";
        }
      } catch (error) {
        if (url) URL.revokeObjectURL(url);
        if (disposed || released) return;
        button.title = error instanceof Error ? error.message : String(error);
        button.textContent=item.kind === "gif" && send ? "Gửi GIF" : "Tải lỗi · Thử lại";
        button.onclick=item.kind === "gif" && send ? send : load;
      } finally {
        button.disabled=false;
        if (released && visible && !disposed) void load();
      }
    };
    if (video || audio || item.spoiler) button.onclick=load;
    else {
      box.dataset.wait="1";
      box.addEventListener("loadphoto",() => {
        visible = true;
        void load();
      },{once:!lazy});
      if (lazy) box.addEventListener("releasephoto",() => {
        visible = false;
        released = true;
        loaded = false;
        if (box.offsetHeight) box.style.minHeight = box.offsetHeight + "px";
        destroy?.();
        destroy = undefined;
        box.querySelector("video")?.pause();
        if (url) URL.revokeObjectURL(url);
        url = "";
        button.textContent = label;
        button.onclick = load;
      });
      this.observer.observe(box);
    }
    return box;
  }
}
