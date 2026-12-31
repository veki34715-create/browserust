// Run locally with Node 22+ after retrieving the Desktop workflow artifacts.
const fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto')
const dir=process.argv[2]||'dist'
const version=fs.readFileSync('Cargo.toml','utf8').match(/^version = "([0-9.]+)"$/m)[1]
const key=crypto.createPrivateKey(fs.readFileSync(path.join(require('node:os').homedir(),'.browserust-releases','ed25519.pem')))
const pub=crypto.createPublicKey(key).export({format:'der',type:'spki'}).subarray(-32)
if(!pub.equals(fs.readFileSync('assets/update.pub')))throw Error('Signing key mismatch')
const assets={}
for (const suffix of ['Windows-x64.bin','Windows-x64.exe','macOS-x86_64.pkg','macOS-arm64.pkg','Ubuntu24-amd64.deb']){
 const name='Browserust-'+version+'-'+suffix
 const data=fs.readFileSync(path.join(dir,name))
 if(data.length<100000||data.length>134217728)throw Error('Unexpected artifact size')
 assets[name]=crypto.createHash('sha256').update(data).digest('hex')
}
const data=Buffer.from(JSON.stringify({version,assets}))
fs.writeFileSync(path.join(dir,'browserust.update'),Buffer.concat([crypto.sign(null,data,key),data]))
fs.writeFileSync(path.join(dir,'SHA256SUMS.txt'),Object.entries(assets).map(([name,digest])=>digest+'  '+name+'\n').join(''))
