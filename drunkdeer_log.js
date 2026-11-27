// Paste this when running the drunkdeer web driver to log packets

const _origSend = HIDDevice.prototype.sendReport;
HIDDevice.prototype.sendReport = async function(reportId, data) {
  const bytes = Array.from(new Uint8Array(data.buffer || data));
  console.log(`[ID ${reportId}]`, bytes.map(b => b.toString(16).padStart(2, '0')).join(' '));
  return _origSend.apply(this, arguments);
};

window.info = async () => {
  const devs = await navigator.hid.getDevices();
  devs.forEach(d => console.log({
    name: d.productName,
    vid: '0x' + d.vendorId.toString(16),
    pid: '0x' + d.productId.toString(16),
    collections: d.collections.map(c => ({ usagePage: '0x' + c.usagePage.toString(16), usage: c.usage }))
  }));
};
