import { execFileSync } from 'node:child_process';

function ps(value) {
  return String(value ?? '').replace(/'/g, "''");
}

function appIdBlock(output, appId) {
  return `# System.AppUserModel.ID: fmtid 9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3, pid 5
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class FreshLauncherAppId {
  [StructLayout(LayoutKind.Sequential)]
  public struct PROPVARIANT {
    public ushort vt;
    public ushort wReserved1;
    public ushort wReserved2;
    public ushort wReserved3;
    public IntPtr pwszVal;
  }
  [StructLayout(LayoutKind.Sequential)]
  public struct PROPERTYKEY {
    public Guid fmtid;
    public int pid;
  }
  [ComImport, Guid("886d8eeb-8cf2-4446-8d02-cdba1dbdcf99"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  public interface IPropertyStore {
    int GetCount(out uint count);
    int GetAt(uint index, out PROPERTYKEY key);
    int GetValue(ref PROPERTYKEY key, out PROPVARIANT value);
    int SetValue(ref PROPERTYKEY key, ref PROPVARIANT value);
    int Commit();
  }
  [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
  public static extern int SHGetPropertyStoreFromParsingName(string path, IntPtr pbc, int flags, ref Guid riid, out IPropertyStore store);

  public static void Set(string path, string id) {
    Guid iid = typeof(IPropertyStore).GUID;
    IPropertyStore store;
    int hr = SHGetPropertyStoreFromParsingName(path, IntPtr.Zero, 4, ref iid, out store);
    if (hr < 0) throw new InvalidOperationException("SHGetPropertyStoreFromParsingName failed: " + hr);
    PROPERTYKEY key = new PROPERTYKEY {
      fmtid = new Guid("9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3"),
      pid = 5
    };
    PROPVARIANT value = new PROPVARIANT();
    value.vt = 31;
    value.pwszVal = Marshal.StringToCoTaskMemUni(id);
    try {
      hr = store.SetValue(ref key, ref value);
      if (hr < 0) throw new InvalidOperationException("SetValue failed: " + hr);
      hr = store.Commit();
      if (hr < 0) throw new InvalidOperationException("Commit failed: " + hr);
    } finally {
      Marshal.FreeCoTaskMem(value.pwszVal);
      Marshal.ReleaseComObject(store);
    }
  }
}
'@
[FreshLauncherAppId]::Set('${ps(output)}', '${ps(appId)}')`;
}

export function buildScript(opts = {}) {
  const lines = [
    "$ErrorActionPreference = 'Stop'",
    '$ws = New-Object -ComObject WScript.Shell',
    `$lnk = $ws.CreateShortcut('${ps(opts.output)}')`,
    `$lnk.TargetPath = '${ps(opts.target)}'`,
    `$lnk.Arguments = '${ps((opts.args ?? []).join(' '))}'`,
    `$lnk.IconLocation = '${ps(opts.icon)},0'`,
    `$lnk.WorkingDirectory = '${ps(opts.cwd)}'`,
    '$lnk.Save()'
  ];
  if (opts.appId) {
    lines.push(appIdBlock(opts.output, opts.appId));
  }
  return lines.join('\n') + '\n';
}

function defaultExec(command, args) {
  execFileSync(command, args, { stdio: 'inherit' });
}

export function writeShortcut(opts, exec = defaultExec) {
  exec('powershell', ['-NoProfile', '-NonInteractive', '-Command', buildScript(opts)]);
}
