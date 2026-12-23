const fs=require("node:fs");
async function run(){
 const [raw,key,model,system,...body]=fs.readFileSync(0,"utf8").split("\0");
 const url=new URL(raw);
 if(url.username||url.password||url.search||url.hash||
   !(url.protocol==="https:" || url.protocol==="http:" && ["localhost","127.0.0.1"].includes(url.hostname)))throw Error();
 if(!url.pathname.endsWith("/chat/completions"))url.pathname=url.pathname.replace(/\/+$/,"")+"/chat/completions";
 const headers={"Content-Type":"application/json"};
 if(key)headers.Authorization="Bearer "+key;
 const resp=await fetch(url,{method:"POST",redirect:"error",headers,signal:AbortSignal.timeout(140000),
 body:JSON.stringify({model,stream:false,messages:[{role:"system",content:system},{role:"user",content:body.join("")}]})});
 if(!resp.ok){console.log("HTTP "+resp.status);process.exitCode=1;return;}
 const text=(await resp.json()).choices?.[0]?.message?.content;
 if(typeof text!=="string"||!text.trim())throw Error();
 process.stdout.write(text);
}
run().catch(()=>{process.exitCode=1;});