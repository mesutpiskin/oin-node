export const initial = () => ({connected:false,generation:null,revision:-1,model:null,models:[],catalog:[],hardware:{},api:{enabled:false},download:null,metrics:{},busy:false,requestId:null,suppressOutput:false,messages:[]});
export function snapshot(state, value){
 if(!value || !Number.isInteger(value.generation)||!Number.isInteger(value.revision)) throw new Error('Geçersiz durum sözleşmesi');
 if(state.generation!==null && value.generation<state.generation)return state;
 if(state.generation===value.generation && value.revision<=state.revision)return state;
 const same=state.generation===value.generation;
 const requestId=value.busy?(value.requestId??null):null;
 return {...state,...value,connected:true,messages:same?state.messages:[],requestId,suppressOutput:same&&requestId===state.requestId?state.suppressOutput:false};
}
export function token(state,e){if(e.generation!==state.generation||e.requestId!==state.requestId||!state.busy||e.sequence!==state.sequence+1)return state; const messages=state.messages.map((m,i)=>i===state.messages.length-1?{...m,text:state.suppressOutput?m.text:m.text+e.text}:m);return {...state,messages,sequence:e.sequence};}
export const recovery = code => ({STALE_SESSION:'Oturum değişti. Durum yenilendi; işlemi yeniden başlatın.',OUT_OF_MEMORY:'Bağlamı kısaltın veya daha küçük model seçin.',DISK_FULL:'Diskte yer açıp tekrar deneyin. Sağlam model kopyası korunur.',HASH_MISMATCH:'Dosya özeti eşleşmedi. Kaynağı doğrulayın ve yeniden indirin.',INVALID_FORMAT:'Tek dosyalı GGUF seçin.',PORT_IN_USE:'Başka bir port seçin; API kapalı kaldı.',IDENTITY_MISMATCH:'Oturum kimliği doğrulanamadı. API’yi kapatıp yeni oturum açın.',ENGINE_CRASH:'Motor durdu. Modeli yeniden yükleyin.',PERMISSION_DENIED:'Dosya erişim iznini kontrol edip yeniden seçin.',BUSY:'Diğer üretimi durdurun veya tamamlanmasını bekleyin.',UNAVAILABLE:'Masaüstü köprüsü hazır değil. Uygulamayı yeniden açın.'}[code]||'İşlem tamamlanamadı. Durumu yenileyip tekrar deneyin.');
export function validPort(value){return /^\d+$/.test(String(value)) && Number(value)>=1024 && Number(value)<=65535;}
export function canGenerate(s){return s.connected && s.model?.status==='ready' && !s.busy;}

export function commandArgs(state,args={}){if(!state.connected||!Number.isInteger(state.generation))throw {code:'UNAVAILABLE'};return {expectedGeneration:state.generation,...args};}
export function beginCancel(state){return {...state,suppressOutput:true};}
export function done(state,e){return e.generation===state.generation&&e.requestId===state.requestId?{...state,busy:false,requestId:null,suppressOutput:false}:state;}
