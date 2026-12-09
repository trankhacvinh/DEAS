import {useRef,useState} from 'react';
import {useI18n} from '../../i18n/I18nProvider';
import {invoke} from '@tauri-apps/api/core';
import {formatBytes,startDownloadsQueue,type DownloadPlan,type DownloadStatus} from '../../lib/downloads';

type Review={plans:DownloadPlan[];verifiedFiles:string[];missingBytes:number;availableBytes:number};

/** Cloud-only convenience UI. The native engine owns identity, space and queue admission. */
export function CloudH3{t('downloads.cloudH3.profile')}({disabled,onStatus}:{disabled:boolean;onStatus:(status:DownloadStatus)=>void}){
 const {t}=useI18n();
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
  <summary>{t('downloads.cloudH3.title')}</summary>
  <p>{t('downloads.cloudH3.intro')}</p>
  <label>Profile <select value={profile} disabled={disabled||busy} onChange={e=>{setProfile(e.target.value);clear();}}>
   <option value="h3-balanced">{t('downloads.cloudH3.balanced')}</option>
   <option value="h3-quality">{t('downloads.cloudH3.quality')}</option>
  </select></label>
  <p>{t('downloads.cloudH3.licenseNotice')}</p>
  <p>{t('downloads.cloudH3.licenseSource')}</p>
  <label><input type="checkbox" checked={accepted} disabled={busy} onChange={e=>{setAccepted(e.target.checked);clear();}}/> {t('downloads.cloudH3.accept')}</label>
  <label><input type="checkbox" checked={auth} disabled={busy} onChange={e=>{setAuth(e.target.checked);clear();}}/> {t('downloads.cloudH3.auth')}</label>
  <button type="button" className="action-button" disabled={disabled||busy||!accepted} onClick={()=>void run()}>{t('downloads.cloudH3.review')}</button>
  {busy&&<p role="status">{t('downloads.cloudH3.checking')}</p>}
  {error&&<p role="alert">{error}</p>}
  {review&&<div>
   <p>{t('downloads.cloudH3.missing',{missing:formatBytes(review.missingBytes),available:formatBytes(review.availableBytes)})}</p>
   <p>{t('downloads.cloudH3.verified',{count:review.verifiedFiles.length})}</p>
   {review.plans.flatMap(p=>p.resources).map(r=><p key={r.id}>{r.label} · {formatBytes(r.size??0)}</p>)}
   {review.plans.length?<button type="button" className="action-button" disabled={disabled||busy||!accepted||review.plans.some(p=>!p.canExecute)} onClick={()=>void start()}>{t('downloads.cloudH3.queue')}</button>:<p role="status">{t('downloads.cloudH3.present')}</p>}
  </div>}
 </details>;
}
