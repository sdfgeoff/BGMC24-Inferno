"use strict";
miniquad_add_plugin({register_plugin(imports) {
  const env=imports.env, clips=[], loops=[], mix=[], wanted=[];
  let ctx;
  const level=(i,g)=>i===0?g:0.78*Math.min(1,g);
  function play(index,rate,loop){
    if (!clips[index]) return;
    const source=ctx.createBufferSource(),gain=ctx.createGain();
    source.buffer=clips[index];source.loop=loop;
    source.playbackRate.value=rate;
    gain.gain.value=level(index,loop?(mix[index]?.[0]??0):1);
    source.connect(gain);gain.connect(ctx.destination);
    source.onended=()=>{source.disconnect();gain.disconnect();};
    source.start();
    if(loop) loops[index]={source,gain};
  }
  env.inferno_clip=(i,p,n)=>{
    if(!ctx){
      ctx=new AudioContext();
      const resume=()=>ctx.resume().catch(console.error);
      document.addEventListener("pointerdown",resume);
      document.addEventListener("keydown",resume);
    }
    ctx.decodeAudioData(wasm_memory.buffer.slice(p,p+n)).then(buffer=>{
      clips[i]=buffer;if(wanted[i])play(i,mix[i]?.[1]??1,true);
    }).catch(console.error);
  };
  env.inferno_mix=(i,g,r)=>{
    mix[i]=[g,r];
    if(loops[i]){
      loops[i].gain.gain.value=level(i,g);
      loops[i].source.playbackRate.value=Math.max(0.001,r);
    }
  };
  env.inferno_play=i=>{wanted[i]=true;play(i,mix[i]?.[1]??1,true);};
  env.inferno_stop=()=>{for(const p of loops) if(p)p.source.stop();loops.length=0;wanted.length=0;};
  env.inferno_hit=r=>play(3,r,false);
}});
