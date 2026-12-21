// Original cut-paper illustration for the fictional Havnhus listings.
{
 const sunset=i===1
 const paint=['#d18b70','#f4e3bf','#b76149','#d7ad53','#8eaeaa','#e6ceaf','#bd7964','#e0ded1','#bf8d58']
 let seed=214+i*11
 const random=()=>{seed=(seed*1664525+1013904223)>>>0;return seed/4294967296}
 const rect=(x,y,w,h,c)=>'<rect x="'+x+'" y="'+y+'" width="'+w+'" height="'+h+'" fill="'+c+'"/>'
 const path=(d,c)=>'<path d="'+d+'" fill="'+c+'"/>'
 const group=(x,y,inside)=>'<g transform="translate('+x+' '+y+')">'+inside+'</g>'
 const circle=(x,y,r,c)=>'<circle cx="'+x+'" cy="'+y+'" r="'+r+'" fill="'+c+'"/>'
 const ink='#294350', shadow='#4c575c'
 let scene='<defs><linearGradient id="sky" x2="0" y2="1"><stop stop-color="'+(sunset?'#f3bf97':'#86bdcc')+'"/><stop offset="1" stop-color="#fff3cd"/></linearGradient><linearGradient id="water" x2="0" y2="1"><stop stop-color="#7fb1b4"/><stop offset="1" stop-color="#387884"/></linearGradient></defs>'+rect(0,0,1024,348,'url(#sky)')+circle(772-i*198,105,66,'#fff5cd')
 for(let n=0;n<11;n++){
   scene+=group(random()*1050-110,50+random()*140,path('M0 5q16-10 33-7q13-20 36-8q26-2 35 10l53 5Z','#fff7e280'))
 }
 for(let n=0;n<7;n++)scene+=group(450+random()*160,32+random()*72,path('M0 0q6-1 9 3q5-6 12-4Q14 0 9 6Q6 2 0 0',ink))
 const spire=group(280+i*210,10,rect(0,157,48,142,'#7d6351')+path('M-6 165L7 143L9 99L22 38L24 0L26 38L39 99L41 143L54 165Z','#426861')+path('M24 7L26 40L38 102L38 142L52 162L24 157Z','#295259')+rect(4,139,40,6,'#a5ac8b')+rect(5,102,38,5,'#90a591')+rect(15,110,5,21,ink)+rect(29,110,5,21,ink)+circle(24,38,4,'#e6bb60'))
 scene+=spire
 function building(n,x,w,top){
   const paintColor=paint[(n+3*i)%paint.length],h=321-top,roof=n%3?'#a2523a':'#445159'
   let g=rect(0,0,w,h,paintColor)+rect(w-7,0,7,h,'#382f392c')+rect(0,h-8,w,8,shadow)
   g+=rect(20,-54,12,32,'#88503e')+rect(18,-56,16,5,shadow)+path('M-4 0L9 -39L'+(w-11)+' -39L'+(w+4)+' 0Z',roof)
   for(let line=0;line<7;line++)g+=rect(9,-36+line*5,w-19,1,'#291c251c')
   g+=rect(-2,-3,w+4,5,'#f8e6c6')+rect(0,2,w,6,'#31221f38')
   const columns=Math.floor(w/25),rows=Math.floor((h-24)/38)
   for(let j=0;j<columns;j++){
     const a=(j+.5)*w/columns-7
     if((j+1)%2)g+=group(a,-21,path('M-4 2L7 -9L19 2V18H-4Z','#d4cbb1')+rect(1,2,12,13,ink)+rect(6,2,2,13,'#e7d9c1'))
     for(let k=0;k<rows;k++){
       const b=13+38*k,panes=random()>.64?'#627981':ink
       g+=group(a,b,rect(-2,-2,18,27,'#f2e8d1')+rect(0,0,14,23,panes)+path('M0 0H14L0 19Z','#acc9cc52')+rect(6,0,2,23,'#f8eed9')+rect(0,8,14,2,'#efe5cf')+rect(-3,24,20,3,'#816c5da1'))
       if(k===rows-1 && j%2===0)g+=rect(a-2,b+21,18,5,'#567155')+rect(a,b+23,15,4,'#9b513b')
     }
   }
   g+=rect(12,h-32,21,32,ink)+rect(15,h-29,15,7,'#729292')+rect(w-34,h-30,22,18,ink)
   if(n%2===1)g+=path('M40 '+(h-34)+'h48l7 10H34Z','#f3e5c4')+rect(36,h-25,58,4,'#974535')
   return group(x,top,g)
 }
 const widths=[132,108,144,104,161,129,130,142,134]
 let buildings='',x=-30
 widths.forEach((w,n)=>{const y=[90,154,180,118,153,132,165,94,105][(n+2*i)%9];buildings+=building(n,x,w,y);x+=w})
 scene+='<g id="row">'+buildings+'</g>'+rect(0,321,1024,9,'#c6af8a')+rect(0,330,1024,19,'#46545a')+rect(0,349,1024,130,'url(#water)')+'<use href="#row" transform="translate(0 565) scale(1 -.67)" opacity=".26"/>'
 for(let k=0;k<35;k++)scene+=rect(k*32,330,10,25,ink)
 for(let k=0;k<185;k++)scene+=rect(random()*1024,352+random()*108,random()*72,1+random()*3,random()>.5?'#e1f4eb55':'#25636e62')
 for(let k=0;k<14;k++){
   let x=random()*1030
   scene+=group(x,287,rect(-2,0,4,36,'#453f36')+circle(-8,2,15,'#52735a')+circle(6,1,16,'#3c6558')+circle(2,-13,15,'#63855a')+circle(-7,-12,10,'#8e9b5b'))
 }
 function boat(x,y,scale){
   let g=rect(57,-153,3,155,ink)+path('M54 -145L4 -16H54Z','#f9f1d8')+path('M64 -133L113 -16H64Z','#fffcf0')+path('M54 -138L54 -16L40 -16Z','#d9d9cc')+path('M62 -150l27 7-27 4Z','#cb553d')+rect(41,-10,49,11,'#ebdfce')+path('M-6 -4H136L116 14H11Z',ink)+rect(3,0,126,3,'#c4745a')+rect(-25,17,182,2,'#deeddf82')
   return group(x,y,'<g transform="scale('+scale+')">'+g+'</g>')
 }
 scene+=boat(65,362,.64)+boat(643,376,.94)+boat(858,360,.45)
 scene+=group(231,382,rect(20,-20,130,24,'#ede1cc')+rect(53,-39,64,23,'#f6efe0')+rect(57,-36,56,13,ink)+rect(78,-51,9,13,ink)+rect(24,-14,122,10,'#507079')+path('M-9 -4H184L164 16H13Z','#844035')+rect(1,0,169,6,'#d8875b')+rect(0,20,170,3,'#a9c7bc'))
 $('scape').innerHTML=scene
}
