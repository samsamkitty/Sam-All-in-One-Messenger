import type {Message,Thread} from './zalo';
import './zalo_tools.css';

type Data=Record<string,any>;
type Host={
 root:HTMLElement; input:HTMLTextAreaElement; current:()=>string; threads:()=>Thread[];
 call:(op:string,data:Data)=>Promise<any>; refresh:(remote:boolean)=>Promise<void>;
 profile:(p:HTMLElement,t:Thread)=>void; shared:(p:HTMLElement,close:()=>void)=>void;
 clearHistory:(thread:Thread)=>void;
 list:()=>void; open:(id:string,name?:string)=>void; hide:(id:string)=>void;
 jump:(id:string,ts:number,mid?:string)=>Promise<void>; error:(e:unknown)=>void;
};
const el=<K extends keyof HTMLElementTagNameMap>(tag:K,text='',cls='')=>{
 const n=document.createElement(tag);n.className=cls;n.textContent=text;return n
};
const parsed=(v:any):Data=>{if(v&&typeof v==='object')return v;try{return JSON.parse(v)||{}}catch{return {}}};
const nameOf=(x:Data)=>String(x.name||x.displayName||x.zaloName||x.zalo_name||x.uid||x.userId||'');
const uidOf=(x:Data)=>String(x.uid||x.userId||x.fid||x.user_id||'');
const stamp=(ts:number)=>new Date(ts).toLocaleString('vi-VN');
const refs=(m:Message)=>({msgId:m.msgId,cliMsgId:m.cliMsgId,ts:m.ts,uid:m.senderUid||''});
const mb=(n:number)=>(n/1048576).toFixed(1)+' MB';
const field=(placeholder:string,type='text')=>{const x=el('input');x.type=type;x.placeholder=placeholder;x.setAttribute('aria-label',placeholder);x.autocomplete='off';return x};
function image(url:string){const i=el('img');i.loading='lazy';i.referrerPolicy='no-referrer';if(/^https:\/\//i.test(url))i.src=url;return i}
const icons:Record<string,string>={'/-heart':'❤️','/-strong':'👍','/-weak':'👎',":')":'😂',':>':'😆',':-(':'😢',':-h':'😡',':-o':'😮'};
export function bankPayload(bin:string,account:string){
 if(!/^\d{6}$/.test(bin)||!/^\d{1,32}$/.test(account))throw Error('Nhập BIN 6 số và số tài khoản hợp lệ');
 const tlv=(k:string,v:string)=>k+String(v.length).padStart(2,'0')+v;
 const payload='000201010211'+tlv('38',tlv('00','A000000727')+tlv('01',tlv('00',bin)+tlv('01',account))+tlv('02','QRIBFTTA'))+'53037045802VN6304';
 let crc=65535;for(const ch of payload){crc^=ch.charCodeAt(0)<<8;for(let i=0;i<8;i++)crc=((crc<<1)^((crc&32768)?4129:0))&65535}
 return payload+crc.toString(16).toUpperCase().padStart(4,'0')
}
export class ZaloTools{
 private layout:HTMLElement;
 private panel=el('section','','zt-panel');
 private bar=el('div','','zt-bar');
 private head=el('div','','zt-head');
 private menu=el('div','','zt-popup');
 private recent=el('div','','zt-recent');
 private reply?:Message;
 private fmt=new Set<string>();
 private tags=new Map<string,string>();
 private labels:Record<string,string>={};
 private filter='';
 private progress?:HTMLElement;
 private stage=0;
 private version=0;
 private syncState:Data={};
 private notice=el('div','','zt-notice');
 private timer=0;
 private selected=new Map<string,Message>();
 private lastSelectedKey='';
 private keyOf(m:Message){return m.msgId||m.cliMsgId||String(m.ts)}
 private get id(){return this.h.current()}
 private get thread(){return this.h.threads().find(t=>t.id===this.id)}
 private btn=(text:string,fn:()=>unknown,cls='')=>{
 const b=el('button',text,'zt-button '+cls);b.type='button';
 b.onclick=async e=>{e.preventDefault();e.stopPropagation();if(b.disabled)return;b.disabled=true;try{await fn()}catch(err){this.h.error(err)}finally{b.disabled=false}};return b};
 private api=(action:string,detail:Data={},id=this.id)=>this.h.call('zTools',{id,detail:{action,...detail}});
 private toast(s:string){clearTimeout(this.timer);this.notice.textContent=s;this.notice.hidden=false;this.timer=window.setTimeout(()=>this.notice.hidden=true,2900)}
 constructor(private h:Host){
 const $=(q:string)=>h.root.querySelector<HTMLElement>(q)!;
 this.layout=$('.z-layout');this.layout.classList.add('zt-layout');this.panel.hidden=this.menu.hidden=this.notice.hidden=this.head.hidden=this.bar.hidden=this.recent.hidden=true;
 this.layout.append(this.panel,this.menu,this.notice);
 this.layout.classList.add('zalo-pc');
 const more=this.btn('',()=>this.home());
 more.innerHTML='<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true"><circle cx="5" cy="12" r="1.25"/><circle cx="12" cy="12" r="1.25"/><circle cx="19" cy="12" r="1.25"/></svg>';
 more.title='Tiện ích Zalo';
 more.setAttribute('aria-label',more.title);
 $('.z-acts').prepend(more);
 const categories=this.btn('Phân loại',()=>this.categories(),'zt-categories');
 $('.z-chips').append(categories);
 this.head.append(this.btn('Tìm tin',()=>this.search(this.id)),this.btn('Thông tin',()=>this.info()));
 const search=h.root.querySelector<HTMLInputElement>('.z-search input')!;
 search.onkeydown=event=>{
   if(event.isComposing)return;
   if(event.key==='Enter'){
     event.preventDefault();
     h.root.querySelector<HTMLButtonElement>('.z-list > button')?.click();
   }else if(event.key==='Escape'){
     search.value='';
     h.list();
     search.blur();
   }
 };
 $('.z-chead').append(this.head);

 $('.z-log').before(this.recent);$('.z-tools').before(this.bar);
 const file=$('.z-file');
 $('.z-row').prepend(file);
 file.title='Chọn nhiều tệp · Tệp và video 1 GiB/tệp · Ảnh 10 MiB';
 $('.z-tools').append(this.btn('Sticker',()=>this.picker('stickers')),this.btn('GIF',()=>this.picker('gifs')),this.btn('Aa',()=>this.format()),this.btn('@',()=>this.members(true)),this.btn('Tìm mọi tin',()=>this.search('')));
 h.input.addEventListener('paste',e=>{
 const f=Array.from(e.clipboardData?.files||[]).find(f=>f.type.startsWith('image/'));if(!f||!this.id)return;e.preventDefault();
 if(f.size>10*1024*1024)return h.error('Ảnh vượt 10 MB');
 const id=this.id,body=this.page('Ảnh từ clipboard'),img=el('img');body.append(img);
 const r=new FileReader();r.onload=()=>{if(!body.isConnected)return;img.src=String(r.result);body.append(this.btn('Gửi ảnh',async()=>{await this.api('paste',{text:img.src.split(',')[1]},id);this.finish(body)},'primary'))};r.readAsDataURL(f)
 });
 h.root.addEventListener('pointerdown',e=>{if(!this.menu.contains(e.target as Node))this.menu.hidden=true},true);
 h.root.addEventListener('keydown',event=>{
   if(event.isComposing||this.layout.hidden||h.root.querySelector('dialog[open]'))return;
   if(event.key==='Escape'){
     if(!this.menu.hidden)this.menu.hidden=true;
     else this.close();
     return;
   }
   if(event.altKey||!(event.metaKey||event.ctrlKey))return;
   const key=event.key.toLowerCase();
   if(key==='f')this.search(event.shiftKey?'':this.id);
   else if(!event.shiftKey&&key==='k'){
     search.focus();
     search.select();
   }else if(!event.shiftKey&&key==='n')this.addFriend();
   else if(event.shiftKey&&key==='t'&&this.id)h.input.focus();
   else if(!event.shiftKey&&/^[1-9]$/.test(key)){
     const row=h.root.querySelectorAll<HTMLButtonElement>('.z-list > button')[Number(key)-1];
     if(!row)return;
     row.click();
     h.root.querySelector('.z-list > .selected')?.scrollIntoView({block:'nearest'});
   }else return;
   event.preventDefault();
 });
 this.layout.addEventListener('scroll',()=>this.menu.hidden=true,true)
 }
 private finish(body:HTMLElement,msg='Đã gửi'){if(!body.isConnected)return;this.close();this.toast(msg);void this.h.refresh(false)}
 private close(){this.stage++;this.panel.hidden=true;this.panel.replaceChildren();this.layout.classList.remove('zt-expanded');this.progress=undefined}
 private page(title:string){
 this.close();this.menu.hidden=true;this.panel.hidden=false;this.layout.classList.add('zt-expanded');
 const menuBtn=this.btn('',()=>this.home()),closeBtn=this.btn('',()=>this.close());
 menuBtn.innerHTML='<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true"><path d="M4 7h16M4 12h16M4 17h16"/></svg>';
 menuBtn.title='Mục lục tiện ích';menuBtn.setAttribute('aria-label',menuBtn.title);
 closeBtn.innerHTML='<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18"/></svg>';
 closeBtn.title='Đóng bảng';closeBtn.setAttribute('aria-label',closeBtn.title);
 const nav=el('div','','zt-nav'),body=el('div','','zt-body');nav.append(menuBtn,el('strong',title),closeBtn);this.panel.append(nav,body);return body
 }
 private ask(text:string,fn:()=>unknown){
 const page=this.page('Xác nhận');page.append(el('p',text),this.btn('Hủy',()=>this.close()),this.btn('Xác nhận',async()=>{await fn();if(page.isConnected)this.close()},'primary'))
 }
 private async act(action:string,data:Data={},id=this.id){
 const version=this.version;await this.api(action,data,id);if(version!==this.version)return;
 this.menu.hidden=true;this.toast('Đã thực hiện');await this.h.refresh(false)
 }
 ready(){const v=this.version;void this.api('labels',{},'').then(x=>{if(v===this.version&&x){this.labels=x;this.h.list()}}).catch(()=>{})}
 reset(){this.version++;this.labels={};this.filter='';this.syncState={};this.notice.hidden=true;this.switchChat(false)}
 switchChat(active=true){this.close();this.menu.hidden=true;this.head.hidden=!active;this.recent.hidden=true;this.selected.clear();this.lastSelectedKey='';this.clearDraft()}
 snapshot(){this.recent.hidden=false;this.recent.replaceChildren(this.btn('↓ Trở về tin mới nhất',()=>this.h.open(this.id)))}
 get browsing(){return !this.recent.hidden}
 private clearDraft(){this.reply=undefined;this.tags.clear();this.fmt.clear();this.showDraft()}
 private clearSelection(){this.selected.clear();this.lastSelectedKey='';this.syncSelectedUI();this.showDraft()}
 private syncSelectedUI(){
  this.layout.querySelectorAll<HTMLElement>('.z-bubble[data-zkey]').forEach(el=>{
   const on=this.selected.has(el.dataset.zkey!);
   el.classList.toggle('zt-selected',on);
   const cb=el.querySelector<HTMLInputElement>('.zt-select-cb');
   if(this.selected.size){
    if(!cb){
     const box=document.createElement('input');box.type='checkbox';box.className='zt-select-cb';
     box.setAttribute('aria-label','Chọn tin nhắn');box.checked=on;
     box.onclick=e=>e.stopPropagation();
     box.onchange=()=>this.toggleBubbleSelect(el.dataset.zkey!,undefined,false);
     el.prepend(box);
    }else cb.checked=on;
   }else cb?.remove();
  });
 }
 private bubbleMsgMap=new Map<string,Message>();
 private toggleBubbleSelect(key:string,msg?:Message,shift=false){
  const m=msg||this.bubbleMsgMap.get(key);if(!m)return;
  if(shift&&this.lastSelectedKey&&this.lastSelectedKey!==key){
   const nodes=[...this.layout.querySelectorAll<HTMLElement>('.z-bubble[data-zkey]')];
   const a=nodes.findIndex(n=>n.dataset.zkey===this.lastSelectedKey);
   const b=nodes.findIndex(n=>n.dataset.zkey===key);
   if(a>=0&&b>=0){
    const [from,to]=a<b?[a,b]:[b,a];
    for(let i=from;i<=to;i++){const k=nodes[i].dataset.zkey!;const row=this.bubbleMsgMap.get(k);if(row)this.selected.set(k,row)}
    this.lastSelectedKey=key;this.syncSelectedUI();this.showDraft();return;
   }
  }
  if(this.selected.has(key))this.selected.delete(key);else this.selected.set(key,m);
  this.lastSelectedKey=key;this.syncSelectedUI();this.showDraft();
 }
 private showDraft(){
 this.bar.replaceChildren();this.bar.hidden=!(this.reply||this.fmt.size||this.selected.size||this.tags.size);
 if(this.reply)this.bar.append(el('span','↩ '+(this.reply.text||this.reply.msg_type)));
 if(this.fmt.size)this.bar.append(el('strong','Aa · '+[...this.fmt].join(' ')));
 if(this.tags.size)this.bar.append(el('small',[...this.tags.keys()].join(' ')));
 if(this.selected.size){
  this.bar.append(this.btn('Chuyển tiếp ('+this.selected.size+')',()=>this.forward([...this.selected.values()])));
  const id=this.id;
  this.bar.append(this.btn('Xóa ('+this.selected.size+')',()=>this.ask('Xóa '+this.selected.size+' tin đã chọn ở phía bạn?',async()=>{
   for(const msg of [...this.selected.values()])await this.api('delete',refs(msg),id);
   this.clearSelection();this.toast('Đã xóa');await this.h.refresh(false);
  }),'danger'));
  this.bar.append(this.btn('Bỏ chọn',()=>this.clearSelection()));
 }
 this.bar.append(this.btn('×',()=>{this.selected.clear();this.lastSelectedKey='';this.syncSelectedUI();this.clearDraft()}))
 }
 sendData(text:string){
 const offset=text.length-text.trimStart().length;text=text.trim();const m=this.reply;
 const quote=m?{mine:m.from==='me',ownerId:m.senderUid,fromUid:m.senderUid,owner:m.sender,fromD:m.sender,msgId:m.msgId,globalMsgId:m.msgId,cliMsgId:m.cliMsgId,cliMsgType:m.msg_type,msg:m.text,ts:m.ts}:undefined;
 const mentions:Data[]=[];
 for(const [name,uid] of this.tags){let pos=text.indexOf(name);while(pos>=0){if(!mentions.some(m=>pos<m.pos+m.len&&pos+name.length>m.pos))mentions.push({uid,pos,len:name.length,type:uid==='-1'?1:0});pos=text.indexOf(name,pos+name.length)}}
 const input=this.h.input,start=Math.max(0,input.selectionStart-offset),end=Math.min(input.selectionEnd-offset,text.length);
 const styles=[...this.fmt].map(st=>({st,start:end>start?start:0,len:end>start?end-start:text.length}));
 return {quote,mentions:mentions.sort((a,b)=>a.pos-b.pos),styles}
 }
 sent(){this.clearDraft()}
 private format(){
 const p=this.page('Định dạng');p.append(el('p','Áp dụng cho đoạn đang chọn khi gửi hoặc cả tin nhắn.'));
 for(const [code,title] of [['b','Đậm'],['i','Nghiêng'],['u','Gạch chân'],['s','Gạch ngang']]){
 const b=this.btn(title,()=>{if(this.fmt.has(code))this.fmt.delete(code);else this.fmt.add(code);b.classList.toggle('primary',this.fmt.has(code));this.showDraft()});b.classList.toggle('primary',this.fmt.has(code));p.append(b)}
 p.append(this.btn('Xong',()=>{this.close();this.h.input.focus()}))
 }
 private insert(text:string){const i=this.h.input;i.setRangeText(text,i.selectionStart,i.selectionEnd,'end');i.focus()}
 private popup(e:MouseEvent,items:HTMLElement[]){
 e.preventDefault();e.stopPropagation();this.menu.replaceChildren(...items);this.menu.hidden=false;
 const r=this.layout.getBoundingClientRect();this.menu.style.left=Math.max(0,Math.min(e.clientX-r.left,r.width-this.menu.offsetWidth-5))+'px';this.menu.style.top=Math.max(0,Math.min(e.clientY-r.top,r.height-this.menu.offsetHeight-5))+'px'
 }
 matches(t:Thread){return !this.filter||this.labels[t.id]===this.filter}
 row(t:Thread,b:HTMLElement){
 const tag=this.labels[t.id];if(t.pinned||tag)b.querySelector('b')?.prepend(el('small',(t.pinned?'Ghim · ':'')+(tag?tag+' · ':''),'zt-tag'));
 b.oncontextmenu=e=>this.popup(e,[
   ...this.threadActions(t),
   this.btn('Xóa lịch sử trò chuyện',()=>{
     this.menu.hidden=true;
     this.h.clearHistory(t);
   },'danger')
 ])
 }
 private threadActions(t:Thread){
 const id=t.id;
 return [this.btn(t.muted?'Bật lại thông báo':'Tắt thông báo',async()=>{
   this.menu.hidden=true;
   await this.api('mute',{num:t.muted?0:-1},id);
   await this.h.refresh(false);
 }),this.btn(t.pinned?'Bỏ ghim':'Ghim lên đầu',async()=>{await this.api('pin',{on:!t.pinned},id);t.pinned=!t.pinned;this.menu.hidden=true;this.close();await this.h.refresh(true)}),
 this.btn('Thông báo và nhãn',()=>this.settings(t)),this.btn('Ẩn bằng PIN',()=>this.pin(id)),this.btn('Tìm tin nhắn',()=>this.search(id))]
 }
 private settings(t:Thread){
 const p=this.page(t.name);p.append(el('h4','Thông báo'));
 for(const [name,num] of [['Bật lại',0],['Tắt 1 giờ',3600],['Tắt 1 ngày',86400],['Tắt vô thời hạn',-1]] as const)
 p.append(this.btn(name,()=>this.act('mute',{num},t.id)));
 const x=field('Nhãn trên máy');x.maxLength=28;x.value=this.labels[t.id]||'';
 p.append(el('h4','Phân loại'),x,this.btn('Lưu nhãn',async()=>{await this.api('label',{text:x.value},t.id);this.labels[t.id]=x.value.trim();this.filter='';this.h.list();this.close()},'primary'))
 }
 private pin(id=''){
 const p=this.page(id?'Ẩn hội thoại':'Bỏ ẩn hội thoại'),x=field('PIN 4 số','password'),y=field('Nhập lại PIN','password');x.maxLength=y.maxLength=4;x.inputMode=y.inputMode='numeric';
 p.append(el('p',id?'Mã chỉ áp dụng trên máy này. Ghi nhớ mã để bỏ ẩn.':'Các hội thoại dùng PIN này sẽ hiện lại và được gỡ PIN trên máy.'),x);if(id)p.append(y);
 p.append(this.btn(id?'Đặt PIN và ẩn':'Bỏ ẩn',async()=>{
 if(!/^\d{4}$/.test(x.value)||(id&&x.value!==y.value))throw Error('Kiểm tra lại mã PIN');
 await this.api(id?'hide':'unhide',{text:x.value},id);if(!p.isConnected)return;
 if(id){delete this.labels[id];this.h.hide(id)}else{this.h.hide("");this.ready()}this.close();await this.h.refresh(true)
 },'primary'))
 }
 private home(){
 const p=this.page('Tiện ích Zalo');
 for(const [l,f] of [['Đồng bộ từ điện thoại',()=>this.sync()],['Tìm trong mọi tin nhắn',()=>this.search('')],['Danh bạ và kết bạn',()=>this.contacts()],['Tạo nhóm',()=>this.contacts('create')],['Bỏ ẩn bằng PIN',()=>this.pin()],['Dung lượng và bộ nhớ đệm',()=>this.storage()]] as const)p.append(this.btn(l,f,'wide'));
 p.append(this.btn('Phân loại',()=>this.categories(),'wide'));
 }
 private categories(){
   const panel=this.page('Phân loại');
   const tags=new Set(Object.values(this.labels).filter(Boolean));
   for(const tag of ['',...tags]){
     panel.append(this.btn(tag||'Tất cả nhãn',()=>{
       this.filter=tag;
       this.h.list();
       this.close();
     },this.filter===tag?'wide primary':'wide'));
   }
   if(!tags.size)panel.append(el('p','Chuột phải vào hội thoại và chọn Thông báo và nhãn để thêm nhãn.'));
 }
 updateCategory(){
   const button=this.layout.querySelector<HTMLButtonElement>('.zt-categories')!;
   button.textContent=this.filter||'Phân loại';
   button.title=button.textContent;
   button.setAttribute('aria-pressed',String(!!this.filter));
 }
 private info(){
 const t=this.thread;if(!t)return;const p=this.page('Thông tin hội thoại');this.h.profile(p,t);p.append(this.btn('Tìm tin nhắn',()=>this.search(t.id)));this.h.shared(p,()=>this.close());p.append(el('h4','Tiện ích'));
 p.append(this.btn('Mở kho nội dung đã đồng bộ',()=>this.media(),'wide'),this.btn('Gửi danh thiếp',()=>this.contacts('card')),this.btn('Tạo VietQR',()=>this.qr()),this.btn('Nhắc hẹn',()=>this.remind()));
 if(t.group)p.append(el('h4','Nhóm'),this.btn('Thành viên',()=>this.members()),this.btn('Bình chọn',()=>this.polls()),this.btn('Mời bạn',()=>this.contacts('invite')),this.btn('Đổi tên',()=>this.rename()),this.btn('Rời nhóm',()=>this.ask('Rời nhóm '+t.name+'?',async()=>{await this.act('leave');this.h.hide(t.id)})));
 p.append(el('h4','Tùy chọn'),...this.threadActions(t))
 }
 progressEvent(v:Data){
 this.syncState=v;if(!this.progress)return;const bar=el('progress');bar.max=100;bar.value=v.percent||0;
 this.progress.replaceChildren(el('p',v.error||v.status||'Chưa đồng bộ'),bar,el('p',(v.percent||0)+'% · '+(v.messages||0)+' tin · '+(v.conversations||0)+' hội thoại'));
 if(v.running)this.progress.append(this.btn('Dừng đồng bộ',()=>this.api('cancel')));
 else for(const [action,label] of [['sync','Đồng bộ bổ sung'],['full','Lấy toàn bộ lịch sử']])this.progress.append(this.btn(label,async()=>{await this.api(action);this.progressEvent(await this.api('status'))}))
 }
 private async sync(){const p=this.page('Đồng bộ điện thoại');p.append(el('p','Mở Zalo trên điện thoại, giữ kết nối và xác nhận yêu cầu nếu được hỏi.'));this.progress=el('div');p.append(this.progress);this.progressEvent(this.syncState);this.progressEvent(await this.api('status'))}
 private async storage(){
 const p=this.page('Dung lượng trên máy'),v=await this.api('storage');
 for(const [n,k] of [['Tin nhắn','db'],['Tệp nội bộ','files'],['Ảnh xem trước','thumbs']])p.append(el('p',n+' · '+mb(v[k])));
 p.append(this.btn('Dọn ảnh xem trước',()=>this.ask('Xóa '+v.count+' ảnh đệm? Giữ lịch sử và tệp đã lưu.',async()=>{const [,bytes]=await this.api('clear');this.toast('Đã dọn '+mb(bytes));await this.storage()})))
 }
 private search(id:string){
 const p=this.page(id?'Tìm trong hội thoại':'Tìm tất cả tin nhắn'),q=field('Nhập từ khóa','search'),out=el('div');let run=0;
 const go=this.btn('Tìm',async()=>{if(!q.value.trim())return;const ticket=++run;out.textContent='Đang tìm…';const rows:Message[]=await this.api('search',{text:q.value},id);if(ticket!==run)return;out.replaceChildren(el('small',rows.length+' kết quả'));
 for(const m of rows){const tid=id||m.thread_id||'';const title=this.h.threads().find(t=>t.id===tid)?.name||m.sender;
 out.append(this.btn(title+' · '+stamp(m.ts)+'\n'+m.text,()=>this.h.jump(tid,m.ts,m.msgId),'wide'))}
 },'primary');q.onkeydown=e=>{if(e.key==='Enter')go.click()};p.append(q,go,out);q.focus()
 }
 decorate(m:Message,b:HTMLElement){
 const id=this.id,c=parsed(m.content),p=parsed(c.params),q=parsed(m.quote||c.quote),key=this.keyOf(m);
 b.dataset.ts=String(m.ts);b.dataset.mid=m.msgId||'';b.dataset.zkey=key;this.bubbleMsgMap.set(key,m);
 if(q.msg||q.msgId)b.prepend(this.btn('↩ '+(q.owner||q.fromD||'')+' · '+(q.msg||'Xem tin gốc'),()=>this.h.jump(id,Number(q.ts),String(q.msgId)),'zt-quote'));
 if(['chat.voice','chat.voice.msg','voice'].includes(m.msg_type)){
 b.dataset.voice='true';
 const play=this.btn('▶ Nghe tin thoại',async()=>{const url=await this.api('voice',refs(m),id);if(!b.isConnected)return;const audio=el('audio');audio.src=url;audio.controls=true;audio.onerror=()=>this.h.error('Định dạng âm thanh không hỗ trợ');play.replaceWith(audio);await audio.play().catch(()=>{})});b.prepend(play)
 }
 if(p.pollId||p.poll_id||c.pollId)b.append(this.btn('Bình chọn · '+(p.question||'Xem'),()=>this.poll(Number(p.pollId||p.poll_id||c.pollId))));
 if(m.msg_type==='chat.contact'||m.msg_type==='chat.vcard'||c.action==='contact'){
 const uid=uidOf(p)||uidOf(c);if(uid)b.append(this.btn('Danh thiếp · '+(c.title||nameOf(p)),()=>this.h.open(uid,c.title||nameOf(p))))
 }
 const styles=parsed(p.styles||c.styles||parsed(c.textProperties).styles);
 const text=b.querySelector('p');if(Array.isArray(styles)&&text&&!text.querySelector('a')&&text.textContent===m.text){
 const boundaries=new Set<number>([0,m.text.length]);const spans=styles.slice(0,100).filter(s=>s&&Number.isInteger(s.start)&&s.start>=0&&s.len>0&&s.start+s.len<=m.text.length);
 for(const s of spans){boundaries.add(s.start);boundaries.add(s.start+s.len)}
 const cuts=[...boundaries].sort((a,b)=>a-b);text.replaceChildren();
 for(let i=1;i<cuts.length;i++){const start=cuts[i-1],part=el('span',m.text.slice(start,cuts[i])),flags=spans.filter(s=>start>=s.start&&start<s.start+s.len).map(s=>s.st).join(',').split(',');
 if(flags.includes('b'))part.style.fontWeight='700';if(flags.includes('i'))part.style.fontStyle='italic';part.style.textDecoration=[flags.includes('u')?'underline':'',flags.includes('s')?'line-through':''].join(' ');text.append(part)}
 }
 const counts=Object.entries(parsed(m.reactions)).filter(([,u])=>Array.isArray(u)&&u.length).map(([k,u])=>(icons[k]||k)+' '+u.length);
 if(counts.length)b.append(el('div',counts.join('  '),'zt-reactions'));
 const openMenu=(e:MouseEvent)=>{
 const picked=window.getSelection()?.toString()||'';
 const actions=el('div','','zt-react');
 for(const icon of ['❤️','👍','😂','😮','😢','😡',''])actions.append(this.btn(icon||'Gỡ',()=>this.act('react',{...refs(m),text:icon},id)));
 const items=[actions,this.btn('Trả lời',()=>{this.menu.hidden=true;this.reply=m;this.showDraft();this.h.input.focus()}),this.btn('Sao chép',async()=>{await navigator.clipboard.writeText(picked||m.text||'');this.menu.hidden=true}),
 this.btn('Chuyển tiếp',()=>this.forward([m])),this.btn(this.selected.has(key)?'Bỏ chọn':'Chọn nhiều tin',()=>{this.menu.hidden=true;this.toggleBubbleSelect(key,m,false)}),
 this.btn('Nhắc hẹn',()=>this.remind(m.text)),this.btn('Đánh dấu sao / bỏ sao',()=>this.act('star',{num:m.ts,text:m.text||m.msg_type},id))];
 if(m.from==='me')items.push(this.btn('Thu hồi',()=>this.ask('Thu hồi tin nhắn này với mọi người?',()=>this.act('recall',refs(m),id))));
 items.push(this.btn('Xóa phía tôi',()=>this.ask('Xóa tin này ở phía bạn?',()=>this.act('delete',refs(m),id)),'danger'));this.popup(e,items)
 };
 const more=el('button','⋯','zt-msg-actions');more.type='button';more.setAttribute('aria-label','Thao tác tin nhắn');
 more.onpointerdown=e=>e.stopPropagation();more.onclick=e=>openMenu(e);b.prepend(more);
 b.oncontextmenu=e=>openMenu(e);
 b.onclick=e=>{
  if(!this.selected.size)return;
  if((e.target as HTMLElement).closest('button,a,input,video,audio'))return;
  this.toggleBubbleSelect(key,m,e.shiftKey);
 };
 if(this.selected.size){
  const on=this.selected.has(key);b.classList.toggle('zt-selected',on);
  const box=document.createElement('input');box.type='checkbox';box.className='zt-select-cb';
  box.setAttribute('aria-label','Chọn tin nhắn');box.checked=on;
  box.onclick=e=>e.stopPropagation();box.onchange=()=>this.toggleBubbleSelect(key,m,false);
  b.prepend(box);
 }
 }
 private forward(messages:Message[]){
 const p=this.page('Chuyển tiếp '+messages.length+' tin'),q=field('Tìm nơi nhận'),list=el('div'),ids=new Set<string>(),id=this.id;
 const send=this.btn('Chuyển tiếp',async()=>{if(!ids.size)throw Error('Chọn nơi nhận');const items=[...ids];
 while(messages.length){await this.api('forward',{...refs(messages[0]),items},id);messages.shift();send.textContent='Còn '+messages.length+' tin'}this.selected.clear();this.showDraft();this.finish(p)},'primary');
 p.append(q,send,list);
 for(const t of this.h.threads()){const b=this.btn(t.name,()=>{if(ids.has(t.id))ids.delete(t.id);else ids.add(t.id);b.classList.toggle('primary',ids.has(t.id));send.textContent='Chuyển tiếp · '+ids.size},'wide');list.append(b)}
 q.oninput=()=>list.querySelectorAll('button').forEach(b=>b.hidden=!b.textContent?.toLowerCase().includes(q.value.toLowerCase()))
 }
 private async media(){
 const p=this.page('Kho hội thoại'),id=this.id,nav=el('div'),list=el('div');p.append(nav,list);list.textContent='Đang tải…';
 const v=await this.api('media');const photos:Data[]=v.photos||[];
 for(const [title,rows] of [['Ảnh',photos.filter(x=>!String(x.type).includes('video'))],['Video',photos.filter(x=>String(x.type).includes('video'))],['Tệp',v.files||[]],['Link',v.links||[]]] as [string,Data[]][]){
 const b=this.btn(title+' '+rows.length,()=>{list.replaceChildren();nav.querySelectorAll('button').forEach(x=>x.classList.toggle('primary',x===b));if(!rows.length)list.textContent='Chưa có nội dung đã đồng bộ';
 for(const x of rows){const link=x.href||x.url;const item=this.btn((x.title||x.description||(title==='Link'?link:title)||title)+'\n'+stamp(x.ts),()=>this.h.jump(id,x.ts,x.msgId),'wide');
 if(x.thumb&&title!=='Link')item.prepend(image(x.thumb));list.append(item);
 if(title==='Link'&&/^https?:\/\//.test(link))list.append(this.btn('Mở link ↗',()=>this.h.call('openLink',{text:link})))}
 });nav.append(b)
 }
 nav.querySelector('button')?.click()
 }
 album(messages:Message[],m:Message,initial:string){
 const photos=messages.filter(x=>['chat.photo','chat.doodle'].includes(x.msg_type));
 let index=photos.findIndex(x=>x===m||(m.msgId&&x.msgId===m.msgId)||(m.cliMsgId&&x.cliMsgId===m.cliMsgId)||(x.ts===m.ts&&x.from===m.from));
 if(index<0){photos.push(m);index=photos.length-1}
 const dlg=this.h.root.querySelector<HTMLDialogElement>('.z-viewer')!,img=el('img'),strip=el('div','','zt-strip'),dock=el('div','','zt-viewer-dock'),frame=el('div','','zt-frame'),label=el('span','','zt-viewer-count'),zoomLabel=el('button','100%','zt-viewer-btn zt-viewer-pct'),id=this.id;
 zoomLabel.type='button';zoomLabel.title='Đặt lại kích thước 100%';
 let turn=0,zoom=1,run=0;
 const transform=()=>{img.style.transform='rotate('+turn+'deg) scale('+zoom+')';img.style.margin=zoom>1?((zoom-1)*38)+'vh '+((zoom-1)*42)+'vw':'auto';zoomLabel.textContent=Math.round(zoom*100)+'%'};
 const markActive=(i:number)=>{Array.from(strip.children).forEach((el,idx)=>el.classList.toggle('active',idx===i))};
 const load=async(i:number,url='')=>{index=(i+photos.length)%photos.length;const ticket=++run;turn=0;zoom=1;transform();label.textContent=(index+1)+' / '+photos.length;markActive(index);img.removeAttribute('src');if(url)img.src=url;
 const target=photos[index];const thumb=strip.children[index] as HTMLButtonElement|undefined;
 if(!url&&thumb?.querySelector('img')?.src)img.src=thumb.querySelector('img')!.src;
 thumb?.scrollIntoView({block:'nearest',inline:'center'});
 try{const data=await this.h.call('zaloPhoto',{id,detail:{...refs(target),large:true}});if(run===ticket&&dlg.open)img.src=data}catch{if(!img.src)img.alt='Không tải được ảnh'}};
 const obs=new IntersectionObserver(entries=>{
   for(const e of entries){
     const t=e.target as HTMLElement;
     const idx=Number(t.dataset.index);
     if(!e.isIntersecting){
       delete t.dataset.visible;
       t.textContent=String(idx+1);
       continue;
     }
     t.dataset.visible="1";
     const x=photos[idx];
     void this.h.call('zaloPhoto',{id,detail:{...refs(x),large:false,strip:true}}).then(url=>{
       if(!t.dataset.visible||!dlg.open||!dlg.contains(t))return;
       const i=el('img');i.src=url;t.replaceChildren(i);
     }).catch(()=>{});
   }
 },{root:strip});
 photos.forEach((_,i)=>{const b=this.btn(String(i+1),()=>load(i));b.dataset.index=String(i);strip.append(b);obs.observe(b)});
 const vbtn=(text:string,title:string,fn:()=>void,cls='')=>{const b=el('button',text,'zt-viewer-btn'+(cls?' '+cls:''));b.type='button';b.title=title;b.onclick=e=>{e.stopPropagation();fn()};return b};
 const sep=()=>el('i','','zt-viewer-sep');
 zoomLabel.onclick=e=>{e.stopPropagation();zoom=1;turn=0;transform()};
 if(photos.length>1)dock.append(vbtn('‹','Ảnh trước',()=>void load(index-1)),label,vbtn('›','Ảnh sau',()=>void load(index+1)),sep());
 dock.append(
   vbtn('−','Thu nhỏ',()=>{zoom=Math.max(.5,Math.round((zoom-.25)*100)/100);transform()}),
   zoomLabel,
   vbtn('+','Phóng to',()=>{zoom=Math.min(4,Math.round((zoom+.25)*100)/100);transform()}),
   vbtn('↻','Xoay 90°',()=>{turn+=90;transform()}),
   sep(),
   vbtn('Đóng','Đóng (Esc)',()=>dlg.close(),'close')
 );
 frame.append(img);
 frame.onclick=e=>{if(e.target===frame)dlg.close()};
 frame.onwheel=e=>{if(!e.ctrlKey&&!e.metaKey&&Math.abs(e.deltaY)<4)return;if(e.ctrlKey||e.metaKey){e.preventDefault();zoom=Math.min(4,Math.max(.5,Math.round((zoom+(e.deltaY<0?.2:-.2))*100)/100));transform()}};
 img.ondblclick=e=>{e.stopPropagation();zoom=zoom>1?1:2;transform()};
 dlg.onclick=e=>{if(e.target===dlg)dlg.close()};
 dlg.onclose=()=>{obs.disconnect();run++;img.removeAttribute("src");dlg.classList.remove('zt-album');dlg.replaceChildren();dlg.onkeydown=null;dlg.onclose=null;dlg.onclick=null};
 dlg.onkeydown=e=>{if(e.key==='ArrowLeft')void load(index-1);else if(e.key==='ArrowRight')void load(index+1);else if(e.key==='+'||e.key==='='){zoom=Math.min(4,zoom+.25);transform()}else if(e.key==='-'){zoom=Math.max(.5,zoom-.25);transform()}else if(e.key==='0'){zoom=1;turn=0;transform()}};
 dlg.classList.add('zt-album');
 if(photos.length>1)dlg.replaceChildren(frame,strip,dock);
 else dlg.replaceChildren(frame,dock);
 dlg.showModal();void load(index,initial)
 }
 private async picker(mode:string){
 const p=this.page('Biểu cảm'),q=field('Từ khóa','search'),list=el('div','','zt-grid'),nav=el('div'),id=this.id;let request=0;
 const render=async(pack?:number)=>{
 const ticket=++request;list.textContent='Đang tải…';if(mode==='emoji'){list.replaceChildren();for(const emoji of '😀 😃 😄 😅 😂 🤣 😊 🥰 😘 😍 😜 🤔 😭 😢 😮 😡 🥹 😎 🤗 🙏 👏 👍 👎 💪 👌 👋 🙌 🤝 ❤️ 💕 💯 🔥 🌹 🎁 🎉 🥳 🍻 ☕ 🌟 ✅'.split(' '))list.append(this.btn(emoji,()=>this.insert(emoji)));return}
 const v=await this.api(pack?'pack':mode,{text:q.value.trim()||(mode==='stickers'?'hello':''),num:pack},id);if(!p.isConnected||ticket!==request)return;list.replaceChildren();
 const rows:Data[]=mode==='stickers'?v.stickers:(Array.isArray(v)?v:v.data_list||v.data?.data_list||v.gifs||v.items||v.data?.items||v.data);
 if(!Array.isArray(rows)||!rows.length){list.textContent='Không có kết quả';return}
 for(const x of rows.slice(0,60)){
 const gif=mode==='gifs',url=gif?(x.gifUrl||x.gif_url||x.url||x.original?.url||x.hd?.url||x.normal?.url||x.images?.original?.url||x.media_formats?.gif?.url):x.url;
 if(gif&&!url)continue;
 const preview=x.thumbUrl||x.thumb_url||x.normal?.url||x.preview?.url||x.thumb||url;
 const b=this.btn('',async()=>{await this.api(gif?'gif':'sticker',gif?{text:url,preview,w:Number(x.width||x.original?.width||240),h:Number(x.height||x.original?.height||240)}:{num:Number(x.id),cat:Number(x.catId||x.cateId||pack||0),kind:Number(x.type||7)},id);this.finish(p)});
 b.title=gif?'Gửi GIF':'Gửi sticker';const img=image(preview);img.alt=b.title;
 if(!gif){const fallback=()=>{void this.h.call('zaloSticker',{id,detail:{sid:Number(x.id)}}).then(v=>{img.onerror=null;img.src=v.src}).catch(()=>{})};img.onerror=fallback;if(!img.src)fallback()}
 b.append(img);list.append(b)
 }
 };
 for(const [k,n] of [['emoji','Emoji'],['stickers','Sticker'],['gifs','GIF']])nav.append(this.btn(n,()=>this.picker(k),mode===k?'primary':''));
 p.append(nav);if(mode!=='emoji'){const find=this.btn('Tìm',()=>render());q.onkeydown=e=>{if(e.key==='Enter')find.click()};p.append(q,find)}
 if(mode==='stickers'){const packs=el('div');p.append(packs);void this.api('packs').then(v=>{for(const x of v?.packs||[])packs.append(this.btn(x.name||'Bộ '+x.id,()=>render(Number(x.id||x.catId))))}).catch(()=>{})}
 p.append(list);await render()
 }
 async contacts(mode='chat'){
 const title=({chat:'Danh bạ',create:'Tạo nhóm',invite:'Mời vào nhóm',card:'Gửi danh thiếp'} as Data)[mode];
 const p=this.page(title),q=field('Lọc theo tên'),name=field('Tên nhóm'),list=el('div'),ids=new Set<string>(),id=this.id;
 if(mode==='chat')p.append(this.btn('Kết bạn',()=>this.addFriend()),this.btn('Lời mời',()=>this.incoming()),this.btn('Tạo nhóm',()=>this.contacts('create')));
 if(mode==='create')p.append(name);
 p.append(q);
 const submit=this.btn(title,async()=>{if(mode==='create'&&(!name.value.trim()||ids.size<2))throw Error('Cần tên và ít nhất hai thành viên');if(!ids.size)throw Error('Chọn thành viên');
 await this.api(mode,{items:[...ids],text:name.value},id);if(!p.isConnected)return;this.close();this.toast('Đã gửi yêu cầu');await this.h.refresh(true)},'primary');
 if(mode==='create'||mode==='invite')p.append(submit);
 const status=el('p'),retry=this.btn('Tải lại danh bạ',()=>load(true));
 status.setAttribute('role','status');retry.hidden=true;
 p.append(status,retry,list);
 const people=new Map<string,Data>(),friends=new Set<string>();
 if(mode==='chat'){
  for(const t of this.h.threads()){
   if(!t.group && !t.bot && !t.id.startsWith('export:'))people.set(t.id,{uid:t.id,name:t.name,avatar:t.avatar});
  }
 }
 const load=async(force=false)=>{
  retry.hidden=true;status.textContent='Đang tải danh bạ…';
  try{
   const rows:Data[]=await this.api('friends',{force},'');
   if(!p.isConnected)return;
   for(const x of rows){const uid=uidOf(x);if(uid){people.set(uid,x);friends.add(uid)}}
   status.textContent=people.size?'':'Chưa có bạn bè đã đồng bộ.';
   retry.hidden=people.size>0;render();
  }catch(error){
   if(!p.isConnected)return;
   status.textContent='Không tải được danh bạ: '+String(error);
   retry.hidden=false;
  }
 };
 function initials(x:string){return x.normalize('NFD').replace(/[\u0300-\u036f]/g,'').toLowerCase().replaceAll('đ','d')}
 const render=()=>{list.replaceChildren();p.onscroll=null;p.scrollTop=0;const matches=[...people.values()].filter(x=>initials(nameOf(x)+' '+(x.phone||'')).includes(initials(q.value.trim())));if(!matches.length)list.textContent='Chưa có liên hệ phù hợp';
 let n=0;
 const showAll=this.btn('Hiện tất cả',()=>more(matches.length),'wide');
 const more=(end:number)=>{
 showAll.remove();
 for(const x of matches.slice(n,end)){const uid=uidOf(x);if(!uid)continue;
 const b=this.btn(nameOf(x),()=>{
 if(mode==='chat')return this.h.open(uid,nameOf(x));
 if(mode==='card')return this.ask('Gửi danh thiếp '+nameOf(x)+' vào '+this.thread?.name+'?',()=>this.act('card',{uid},id));
 if(ids.has(uid))ids.delete(uid);else ids.add(uid);b.classList.toggle('primary',ids.has(uid));submit.textContent=title+' · '+ids.size
 },'wide');b.classList.toggle('primary',ids.has(uid));if(x.avatar)b.prepend(image(x.avatar));list.append(b);
 if(mode==='chat'&&friends.has(uid))b.oncontextmenu=e=>this.popup(e,[this.btn('Xóa bạn',()=>this.ask('Xóa kết bạn với '+nameOf(x)+'?',async()=>{await this.api('unfriend',{uid});b.remove()}),'danger')])
 }
 n=Math.min(end,matches.length);
 if(n<matches.length)list.append(showAll);
 else p.onscroll=null;
 };
 p.onscroll=()=>{
  if(p.scrollHeight-p.scrollTop-p.clientHeight<=64)more(n+80);
 };
 more(80);
 };render();q.oninput=render;await load()
 }
 addFriend(){
 const p=this.page('Kết bạn'),phone=field('Số điện thoại','tel'),msg=field('Lời chào'),out=el('div');msg.value='Xin chào, mình muốn kết bạn với bạn.';
 p.append(phone,this.btn('Tìm người dùng',async()=>{out.replaceChildren();const v=await this.api('lookup',{text:phone.value});const x=v.data||v,uid=uidOf(x);if(!uid)throw Error('Không tìm thấy tài khoản');
 out.append(el('p',nameOf(x)),this.btn('Nhắn tin',()=>this.h.open(uid,nameOf(x))),msg,this.btn('Gửi lời mời',async()=>{await this.api('request',{uid,text:msg.value});this.finish(p)},'primary'))}),out)
 }
 private async incoming(){
 const p=this.page('Lời mời kết bạn'),rows=await this.api('incoming');if(!rows.length)p.append(el('p','Chưa có lời mời'));
 for(const x of rows){const row=el('div');row.append(el('p',nameOf(x)+' · '+(x.msg||'')));for(const [a,n] of [['accept','Đồng ý'],['reject','Từ chối']])row.append(this.btn(n,async()=>{await this.api(a,{uid:uidOf(x)});row.remove()}));p.append(row)}
 }
 private rename(){const p=this.page('Đổi tên nhóm'),q=field('Tên nhóm mới');q.value=this.thread?.name||'';p.append(q,this.btn('Lưu',async()=>{if(!q.value.trim())return;await this.api('rename',{text:q.value});if(!p.isConnected)return;this.close();await this.h.refresh(true)}))}
 private async members(tag=false){
 if(!this.thread?.group)throw Error('Chỉ nhắc tên được trong nhóm');
 const p=this.page(tag?'Nhắc thành viên':'Thành viên'),q=field('Tìm thành viên'),list=el('div'),id=this.id;
 const mention=(label:string,uid:string)=>{this.tags.set('@'+label,uid);this.insert('@'+label+' ');this.showDraft();this.close()};
 if(tag)p.append(this.btn('@all',()=>mention('all','-1')));p.append(q,list);const v=await this.api('group');
 for(const m of v.members||[]){const uid=uidOf(m),label=nameOf(m);if(!uid)continue;
 const row=el('div');row.append(this.btn(tag?'@'+label:label,()=>tag?mention(label,uid):this.h.open(uid,label)));
 if(!tag)row.append(this.btn('Mời ra',()=>this.ask('Mời '+label+' ra khỏi nhóm?',()=>this.act('remove',{items:[uid]},id)),'danger'));list.append(row)}
 q.oninput=()=>list.querySelectorAll('div').forEach(b=>b.hidden=!b.textContent?.toLowerCase().includes(q.value.toLowerCase()))
 }
 private async polls(){
 const p=this.page('Bình chọn nhóm');p.append(this.btn('Tạo bình chọn',()=>this.newPoll(),'primary'));
 for(const [id,raw] of await this.api('polls')){const v=parsed(raw);p.append(this.btn(v.question||v.title||'Bình chọn '+id,()=>this.poll(id),'wide'))}
 }
 private newPoll(question='',options:string[]=[]){
 const p=this.page('Tạo bình chọn'),q=field('Câu hỏi'),opts=el('textarea'),multi=field('Nhiều lựa chọn','checkbox'),label=el('label',' Chọn nhiều đáp án');
 opts.placeholder='Mỗi dòng một lựa chọn';opts.rows=5;q.value=question;opts.value=options.join('\n');label.prepend(multi);p.append(q,opts,label,this.btn('Tạo',async()=>{const items=[...new Set(opts.value.split('\n').map(x=>x.trim()).filter(Boolean))];if(items.length<2||!q.value.trim())throw Error('Cần câu hỏi và ít nhất 2 lựa chọn');
 await this.api('poll',{text:q.value,items,multi:multi.checked});this.finish(p,'Đã tạo bình chọn')},'primary'))
 }
 private async poll(num:number){
 const p=this.page('Bình chọn'),v=await this.api('detail',{num}),x=v.poll_detail||v.pollDetail||v.data||v,options:Data[]=x.options||x.option_list||[];
 const title=x.question||x.title||'Bình chọn',names=options.map(o=>o.content||o.title||String(o)),chosen:HTMLInputElement[]=[];
 p.append(el('strong',title));
 const closed=x.closed||x.locked||x.isLocked||x.is_locked;
 options.forEach((o,i)=>{const l=el('label',names[i]+' · '+(o.votes||o.vote_count||o.voters?.length||0)),b=field(names[i],x.allow_multi||x.allowMulti||x.allow_multi_choices?'checkbox':'radio');b.name='vote'+this.stage;b.value=String(o.option_id||o.optionId||o.id||i+1);b.checked=!!o.voted;b.disabled=!!closed;chosen.push(b);l.prepend(b);p.append(l)});
 if(!closed){p.append(this.btn('Gửi phiếu',async()=>{const choices=chosen.filter(b=>b.checked).map(b=>Number(b.value));if(!choices.length)throw Error('Chọn đáp án');await this.api('vote',{num,choices});this.finish(p)},'primary'));
 const add=field('Phương án mới');p.append(add,this.btn('Thêm phương án',async()=>{if(add.value.trim()){await this.api('addOption',{num,items:[add.value.trim()]});if(p.isConnected)await this.poll(num)}}),this.btn('Khóa bình chọn',()=>this.ask('Dừng nhận phiếu?',()=>this.act('closePoll',{num}))))}
 p.append(this.btn('Nhân bản',()=>this.newPoll(title,names)))
 }
 private remind(text=''){
 const p=this.page('Nhắc hẹn'),title=field('Nội dung nhắc hẹn'),time=field('Thời gian','datetime-local');title.value=text;const date=new Date(Date.now()+3600000);time.value=new Date(date.getTime()-date.getTimezoneOffset()*60000).toISOString().slice(0,16);
 p.append(title,time,this.btn('Tạo nhắc hẹn',async()=>{const num=new Date(time.value).getTime();if(!(num>Date.now())||!title.value.trim())throw Error('Nhập nội dung và thời gian trong tương lai');await this.api('remind',{num,text:title.value});this.finish(p,'Đã tạo nhắc hẹn')},'primary'))
 }
 private qr(){
 const p=this.page('VietQR'),bin=field('BIN ngân hàng · 6 số'),account=field('Số tài khoản'),out=el('div');bin.inputMode=account.inputMode='numeric';const id=this.id;
 p.append(bin,account,this.btn('Tạo mã trên máy',async()=>{const b=bin.value.trim(),a=account.value.trim(),data=bankPayload(b,a),qr=await import('qrcode');const img=el('img');img.src=await qr.toDataURL(data,{width:512,margin:4});out.replaceChildren(img,el('p','Kiểm tra BIN '+b+' và số tài khoản '+a+' trước khi gửi.'),this.btn('Gửi mã vào '+this.thread?.name,async()=>{await this.api('paste',{text:img.src.split(',')[1]},id);this.finish(p)},'primary'))}),out);bin.oninput=account.oninput=()=>out.replaceChildren()
 }
}

