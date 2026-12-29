import test from 'node:test';import assert from 'node:assert/strict';
import {captureControls,restoreControls} from './interaction.mjs';
test('render restoration preserves unsent values, focus and text selection',()=>{
 for(const id of ['field-composer','field-port','field-context','field-model']){
 const before={id,value:id==='field-port'?'9876':'unsent',selectionStart:id==='field-composer'?2:null,selectionEnd:id==='field-composer'?5:null,selectionDirection:'backward'};
 const doc={activeElement:before};const root={ownerDocument:doc,querySelectorAll:()=>[before],contains:n=>n===after};
 const saved=captureControls(root);let focused=false;let selection;
 const after={value:'snapshot default',focus:()=>{focused=true;},setSelectionRange:(...args)=>{selection=args;}};doc.getElementById=key=>key===id?after:null;
 restoreControls(root,saved);assert.equal(after.value,before.value);assert.equal(focused,true);if(id==='field-composer')assert.deepEqual(selection,[2,5,'backward']);
 }
});
