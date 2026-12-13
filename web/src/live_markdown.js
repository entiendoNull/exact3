// Only the module loads asynchronously. Never capture a node or a source
// across that boundary. The new turn reads the current document.
const liveResults=new Map();
let liveReader,readerWarning=false;
function readerUnavailable(){
  liveReader=null;
  liveResults.clear();
  if(!readerWarning)console.warn('Exact could not load live Markdown. Showing literal text.');
  readerWarning=true;
}
Promise.resolve().then(()=>WebAssembly.instantiate(Uint8Array.from(atob('/*reader*/'),c=>c.charCodeAt(0))))
  .then(({instance})=>{
    if(hidden)return;
    liveReader=instance.exports;
    if(turn(()=>{})!=='Accepted')readerUnavailable();
  }).catch(readerUnavailable);
function liveMarkdown(site,text,k){
  const literal={text};
  if(!liveReader||text.length>16384)return literal;
  const prior=liveResults.get(site);
  if(prior?.text===text)return prior.result;
  try{
    const bytes=new TextEncoder().encode(text);
    if(bytes.length>16384)return literal;
    const reader=liveReader,addr=reader.prepare(bytes.length);
    new Uint8Array(reader.memory.buffer,addr,bytes.length).set(bytes);
    const start=reader.parse();
    let result=literal;
    if(start){
      const view=new DataView(reader.memory.buffer,start,reader.size());
      const decode=new TextDecoder(),children=[];
      for(let pos=0;pos<view.byteLength;){
        const flags=view.getUint8(pos),weight=view.getUint16(pos+1,true);
        const scale=view.getFloat32(pos+3,true),len=view.getUint32(pos+7,true);
        pos+=11;
        let style='white-space:pre-wrap;';
        if(weight)style+='font-weight:'+weight+';';
        if(scale!==1)style+='font-size:'+scale+'em;';
        if(flags&1)style+='font-style:italic;';
        if(flags&2)style+='font-family:monospace;';
        if(flags&4)style+='text-decoration:line-through;';
        children.push({tag:'span',key:'m'+site+'-'+children.length+k,attrs:{style},
          text:decode.decode(new Uint8Array(view.buffer,start+pos,len))});
        pos+=len;
      }
      result={children};
    }
    liveResults.set(site,{text,result});
    return result;
  }catch{readerUnavailable();return literal;}
}
