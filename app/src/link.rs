use std::{io::{Read,Write},thread,sync::mpsc::{self,Receiver,SyncSender,TryRecvError}};
#[derive(Debug)]
pub enum Event {Open,Rx(Vec<u8>),Tx(usize),Error(String)}
use std::sync::{Arc,atomic::{AtomicBool,Ordering}};
pub struct Link{stop:Arc<AtomicBool>,tx:SyncSender<Vec<u8>>,rx:Receiver<Event>}
impl Link{
 pub fn start(name:String,baud:u32)->Self{
    let (tx,input)=mpsc::sync_channel::<Vec<u8>>(4);
    let (output,rx)=mpsc::sync_channel(64);
    let stop=Arc::new(AtomicBool::new(false));let cancelled=stop.clone();
    thread::spawn(move||{
        let run=||->Result<(),String>{
            let mut file=if name=="LOOP"{None}else{Some(crate::port::open(&name,baud)?)};
            let emit=|event| output.send(event).map_err(|_|"会话已关闭".to_string());
            emit(Event::Open)?;
            let mut buf=[0;2048];
            while !cancelled.load(Ordering::Acquire){
                if let Some(f)=file.as_mut(){
                    match input.try_recv(){
                        Ok(data)=>{
                            f.write_all(&data).map_err(|e|format!("串口写入中断，可能已发送部分数据。{e}"))?;
                            emit(Event::Tx(data.len()))?;
                        }
                        Err(TryRecvError::Empty)=>{}
                        Err(TryRecvError::Disconnected)=>break,
                    }
                    let n=f.read(&mut buf).map_err(|e|format!("串口读取失败。{e}"))?;
                    if n>0{emit(Event::Rx(buf[..n].to_vec()))?;}
                }else{
                    let Ok(data)=input.recv() else{break};
                    emit(Event::Tx(data.len()))?;
                    emit(Event::Rx(data))?;
                }
            }
            Ok(())
        };
        if let Err(e)=run(){let _=output.send(Event::Error(e));}
    });
    Self{tx,rx,stop}
 }
 pub fn poll(&mut self)->Option<Event>{
    match self.rx.try_recv(){
        Ok(e)=>Some(e),
        Err(TryRecvError::Empty)=>None,
        Err(TryRecvError::Disconnected)=>Some(Event::Error("连接已结束".into())),
    }
 }
 pub fn send(&self,data:Vec<u8>)->Result<(),String>{
    if data.is_empty()||data.len()>4096{return Err("单次发送 1 至 4096 字节".into())}
    self.tx.try_send(data).map_err(|_|"串口忙或已关闭".into())
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]
 fn loopback(){
    let l=Link::start("LOOP".into(),115200);
    let next=||l.rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap();
    assert!(matches!(next(),Event::Open));
    for a in ["串口测试\r\n".as_bytes().to_vec(),vec![0,255,3,128]]{
        l.send(a.clone()).unwrap();
        assert!(matches!(next(),Event::Tx(n) if n==a.len()));
        assert!(matches!(next(),Event::Rx(v) if v==a));
    }
    assert!(l.send(vec![0;4097]).is_err());
 }
}
impl Drop for Link{fn drop(&mut self){self.stop.store(true,Ordering::Release);}}
