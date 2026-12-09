import {useRef,useState} from 'react';
import {invoke} from '@tauri-apps/api/core';
import {formatBytes,startDownloadsQueue,type DownloadPlan,type DownloadStatus} from '../../lib/downloads';

type Review={plans:DownloadPlan[];verifiedFiles:string[];missingBytes:number;availableBytes:number};

/** Cloud-only convenience UI. The native engine owns identity, space and queue admission. */
export function CloudH3Profile({disabled,onStatus}:{disabled:boolean;onStatus:(status:DownloadStatus)=>void}){
 const [profile,setProfile]=useState('h3-balanced'),[accepted,setAccepted]=useState(false),[auth,setAuth]=useState(false);
 const [review,setReview]=useState<Review|null>(null),[busy,setBusy]=useState(false),[error,setError]=useState('');
 const lock=useRef(false);
 const clear=()=>{setReview(null);setError('');};
 const run=async()=>{
  if(disabled||lock.current||!accepted)return;
  lock.current=true;setBusy(true);clear();
  try{setReview(await invoke<Review>('native_download_cloud_h3_plan',{profile,licenseAccepted:accepted,authenticated:auth}));}
  catch(e){setError(String(e));}finally{lock.current=false;setBusy(false);}
 };
 const start=async()=>{
  if(disabled||lock.current||!accepted||!review?.plans.length||review.plans.some(p=>!p.canExecute))return;
  lock.current=true;setBusy(true);setError('');
  try{const status=await startDownloadsQueue(review.plans.map(p=>p.id));setReview(null);onStatus(status);}
  catch(e){setError(String(e));setReview(null);}finally{lock.current=false;setBusy(false);}
 };
 return <details className="download-picker">
  <summary>RunPod · MiniMax H3 minimal model profiles (experimental)</summary>
  <p>Only the selected checkpoint and shared companions. GPU inference has not been accepted.</p>
  <label>Profile <select value={profile} disabled={disabled||busy} onChange={e=>{setProfile(e.target.value);clear();}}>
   <option value="h3-balanced">Balanced Q4_K_M · 28.16 GB</option>
   <option value="h3-quality">Quality candidate Q8_0 · 34.03 GB</option>
  </select></label>
  <p>Read the MiniMax H3 Community License Agreement on the publisher model card before use. The EU, UK, South Korea and US are excluded unless separately authorized. Verify both your eligibility and the actual deployment location.</p>
  <p>License source: https://huggingface.co/MiniMaxAI/MiniMax-H3/blob/main/LICENSE</p>
  <label><input type="checkbox" checked={accepted} disabled={busy} onChange={e=>{setAccepted(e.target.checked);clear();}}/> I have reviewed the current license and confirm that my use and deployment are authorized.</label>
  <label><input type="checkbox" checked={auth} disabled={busy} onChange={e=>{setAuth(e.target.checked);clear();}}/> Use my configured Hugging Face credential if required</label>
  <button type="button" className="action-button" disabled={disabled||busy||!accepted} onClick={()=>void run()}>Review files and disk space</button>
  {busy&&<p role="status">Checking source pointers and local SHA-256. Large existing files may take time to verify.</p>}
  {error&&<p role="alert">{error}</p>}
  {review&&<div>
   <p>Missing: {formatBytes(review.missingBytes)} · Available: {formatBytes(review.availableBytes)} (binary units)</p>
   <p>{review.verifiedFiles.length} verified existing files will be reused.</p>
   {review.plans.flatMap(p=>p.resources).map(r=><p key={r.id}>{r.label} · {formatBytes(r.size??0)}</p>)}
   {review.plans.length?<button type="button" className="action-button" disabled={disabled||busy||!accepted||review.plans.some(p=>!p.canExecute)} onClick={()=>void start()}>Confirm and queue missing files</button>:<p role="status">All profile files are present and verified.</p>}
  </div>}
 </details>;
}
