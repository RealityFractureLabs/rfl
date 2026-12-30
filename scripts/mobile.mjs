import {Game,fnv} from './lib/harness.mjs';
import assert from 'node:assert/strict';
const saved = new Uint32Array(128);
saved[0]=0x574c4643; saved[1]=2; saved[3]=7; saved[4]=1234; saved[5]=3;
saved[10]=1; saved[11]=6; saved[12]=3; saved[13]=7; saved[17]=1; saved[41]=1; saved[45]=30;
saved.set(new Game().save().subarray(58,88),46); saved[2]=fnv(saved.subarray(3));
for(const [w,h] of [[568,320],[667,375],[844,390],[320,568],[390,844],[768,1024],[1024,768]]){
 for(const resume of [false,true]){
 const g=new Game({w,h,touch:true});
 if(resume)assert(g.load(saved));
 g.run(30);
 for(const label of ['Mobile support is experimental','Experimental','Play with a friend','New run','Range','Workshop',...(resume?['Continue: base 6','Best score 1234   Bases cleared 7']:[])]){
 const [x,y]=g.at(label);
 assert(x>=0&&x<w&&y>=0&&y<h-6,[w,h,label,x,y].join(' '));
 }
 g.tap(...g.at(resume?'Continue: base 6':'New run'));g.run(15);
 assert(g.has(resume?'Base 6':'Base 1'),[w,h,resume].join(' '));
 }
 console.log(w,h,'new and saved ok')
}
const g=new Game({w:844,h:390,touch:true}).run(30);
g.tap(...g.at('Range'));g.run(150);
g.finger(1,151,284);g.run(2);g.finger(1,201,284);
for(let i=0;i<100&&!g.has('RFL-002');i++)g.run(1);
g.lift(1);g.run(30);assert(g.has('RFL-002'),'Touch discovery did not appear');
g.run(90);assert(g.save()[9]>>>22&2,'Touch discovery not remembered');
console.log('Touch discovery registered and remembered')
