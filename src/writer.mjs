import { execFileSync } from 'node:child_process';

function ps(value) {
  return String(value ?? '').replace(/'/g, "''");
}

export function buildScript(opts = {}) {
  const target = ps(opts.target);
  const args = ps((opts.args ?? []).join(' '));
  const output = ps(opts.output);
  const icon = ps(opts.icon);
  const cwd = ps(opts.cwd);
  const appId = ps(opts.appId);

  const lines = [
    '$ErrorActionPreference = ' + "'Stop'",
    '$ws = New-Object -ComObject WScript.Shell',
    `$lnk = $ws.CreateShortcut('${output}')`,
    `$lnk.TargetPath = '${target}'`,
    `$lnk.Arguments = '${args}'`,
    `$lnk.IconLocation = '${icon},0'`,
    `$lnk.WorkingDirectory = '${cwd}'`,
    '$lnk.Save()'
  ];

  if (opts.appId) {
    lines.push(`# System.AppUserModel.ID: fmtid 9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3, pid 5
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class FreshLauncherAppId {
  [StructLayout(LayoutKind.Sequential, Pack = 4)]
  public struct PROPERTYKEY {
    public Guid fmtid;
    public int pid;
  }
  [StructLayout(LayoutKind.Explicit)]
  public sealed class PropVariant : IDisposable {
    [FieldOffset(0)] public ushort vt;
    [FieldOffset(8)] public IntPtr ptr;
    public PropVariant() {}
    public PropVariant(string value) { vt = 31; ptr = Marshal.StringToCoTaskMemUni(value); }
    public void Dispose() { if (ptr != IntPtr.Zero) { Marshal.FreeCoTaskMem(ptr); ptr = IntPtr.Zero; } }
  }
  [ComImport, Guid("000214F9-0000-0000-C000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  public interface IShellLinkW {
    uint GetPath(StringBuilder pszFile, int cch, IntPtr pfd, uint fFlags);
    uint GetIDList(out IntPtr ppidl);
    uint SetIDList(IntPtr pidl);
    uint GetDescription(StringBuilder pszName, int cch);
    uint SetDescription([MarshalAs(UnmanagedType.LPWStr)] string s);
    uint GetWorkingDirectory(StringBuilder pszDir, int cch);
    uint SetWorkingDirectory([MarshalAs(UnmanagedType.LPWStr)] string s);
    uint GetArguments(StringBuilder pszArgs, int cch);
    uint SetArguments([MarshalAs(UnmanagedType.LPWStr)] string s);
    uint GetHotKey(out ushort w);
    uint SetHotKey(ushort w);
    uint GetShowCmd(out int i);
    uint SetShowCmd(int i);
    uint GetIconLocation(StringBuilder pszIcon, int cch, out int piIcon);
    uint SetIconLocation([MarshalAs(UnmanagedType.LPWStr)] string s, int iIcon);
    uint SetRelativePath([MarshalAs(UnmanagedType.LPWStr)] string s, uint dwReserved);
    uint Resolve(IntPtr hwnd, uint fFlags);
    uint SetPath([MarshalAs(UnmanagedType.LPWStr)] string s);
  }
  [ComImport, Guid("0000010b-0000-0000-C000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  public interface IPersistFile {
    uint GetClassID(out Guid pClassID);
    uint IsDirty();
    uint Load([MarshalAs(UnmanagedType.LPWStr)] string pszFileName, uint dwMode);
    uint Save([MarshalAs(UnmanagedType.LPWStr)] string pszFileName, [MarshalAs(UnmanagedType.Bool)] bool fRemember);
    uint SaveCompleted([MarshalAs(UnmanagedType.LPWStr)] string pszFileName);
    uint GetCurFile(out IntPtr ppszFileName);
  }
  [ComImport, Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  public interface IPropertyStore {
    uint GetCount(out uint cProps);
    uint GetAt(uint iProp, out PROPERTYKEY pkey);
    uint GetValue(ref PROPERTYKEY key, [Out] PropVariant pv);
    uint SetValue(ref PROPERTYKEY key, [In] PropVariant pv);
    uint Commit();
  }
  [ComImport, ClassInterface(ClassInterfaceType.None), Guid("00021401-0000-0000-C000-000000000046")]
  public class CShellLink {}
  public static void Set(string path, string id) {
    IShellLinkW link = (IShellLinkW)new CShellLink();
    IPersistFile persist = (IPersistFile)link;
    uint hr = persist.Load(path, 2);
    if (hr > 1) throw new InvalidOperationException("IPersistFile.Load failed: " + hr.ToString("X"));
    IPropertyStore store = (IPropertyStore)link;
    PROPERTYKEY key = new PROPERTYKEY {
      fmtid = new Guid("9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3"),
      pid = 5
    };
    using (PropVariant value = new PropVariant(id)) {
      hr = store.SetValue(ref key, value);
      if (hr > 1) throw new InvalidOperationException("IPropertyStore.SetValue failed: " + hr.ToString("X"));
      hr = store.Commit();
      if (hr > 1) throw new InvalidOperationException("IPropertyStore.Commit failed: " + hr.ToString("X"));
    }
    hr = persist.Save(path, true);
    if (hr > 1) throw new InvalidOperationException("IPersistFile.Save failed: " + hr.ToString("X"));
    Marshal.FinalReleaseComObject(link);
  }
}
'@
[FreshLauncherAppId]::Set('${output}', '${appId}')`);
  }

  return lines.join('\n') + '\n';
}

function defaultExec(command, args) {
  execFileSync(command, args, { stdio: 'inherit' });
}

export function writeShortcut(opts, exec = defaultExec) {
  exec('powershell', ['-NoProfile', '-NonInteractive', '-Command', buildScript(opts)]);
}
