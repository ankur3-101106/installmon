"""Offline installer tests. Every write and process stays inside a temporary fixture."""
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
BINARY = '''#!/usr/bin/env python3
import json,os,sys
args=sys.argv[1:]
if args == ['--version']:
    print('installmon fixture');sys.exit(0)
if args[:1] == ['--system']: args=args[1:]
if args == ['service','--help']:
    sys.exit(2 if os.environ.get('FIXTURE_OLD_BINARY') else 0)
if args == ['service','status','--json']:
    print(json.dumps({'state':'Running' if os.environ.get('FIXTURE_RUNNING') else 'Stopped'}));sys.exit(0)
with open(os.environ['FIXTURE_ACTIONS'],'a') as log: log.write(json.dumps(sys.argv[1:])+'\\n')
if os.environ.get('FIXTURE_SERVICE_FAIL'):sys.exit(1)
'''


def executable(path, text):
    path.write_text(text)
    path.chmod(0o755)
    return path


class InstallerTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix='installmon-installer-test-')
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        for name in ['home', 'tools', 'work', 'assets', 'destination', 'custom build']:
            (self.root / name).mkdir()
        self.binary = executable(self.root / 'custom build' / 'fixture-binary', BINARY)
        self.destination = self.root / 'destination' / 'installmon'
        self.scope = '--system' if os.geteuid() == 0 else '--user'
        self.env = dict(os.environ, HOME=str(self.root/'home'), XDG_DATA_HOME=str(self.root/'home/data'),
                        TMPDIR=str(self.root/'work'), CI='true', NO_COLOR='1',
                        PATH=str(self.root/'tools')+os.pathsep+os.environ['PATH'],
                        FIXTURE_ROOT=str(self.root), FIXTURE_ACTIONS=str(self.root/'actions'))
        executable(self.root/'tools/uname', '#!/bin/sh\ncase "$1" in -s) echo Linux;; -m) echo x86_64;; esac\n')
        executable(self.root/'tools/ldd', '#!/bin/sh\necho "GNU libc"\n')
        executable(self.root/'tools/sudo', '''#!/usr/bin/env python3
import os,subprocess,sys
if sys.argv[1:] == ['-v']:sys.exit(0)
a=sys.argv[1:]
if a[:1]==['--']:a=a[1:]
sys.exit(subprocess.call(a))
''')
        executable(self.root/'tools/cargo', '''#!/usr/bin/env python3
import json,os,sys
from pathlib import Path
root=Path(os.environ['FIXTURE_ROOT'])
(root/'cargo-called').write_text(' '.join(sys.argv[1:]))
if os.environ.get('FIXTURE_BUILD_FAIL'):
    print(json.dumps({'reason':'compiler-message','message':{'rendered':'fixture build failure'}}));sys.exit(1)
print(json.dumps({'reason':'compiler-artifact','target':{'name':'installmon'},'executable':str(root/'custom build'/'fixture-binary')}))
''')
        executable(self.root/'tools/curl', '''#!/usr/bin/env python3
import json,os,shutil,sys
from pathlib import Path
args=sys.argv[1:]; root=Path(os.environ['FIXTURE_ROOT'])
url=next(a for a in args if a.startswith('https://'))
out=Path(args[args.index('-o')+1])
with (root/'requests').open('a') as log:log.write(url+'\\n')
if url.endswith('/releases/latest'):out.write_text(json.dumps({'tag_name':'v9.0.0'}));sys.exit(0)
if url.endswith('/main/install.sh'):shutil.copyfile(os.environ['FIXTURE_INSTALLER'],out);sys.exit(0)
asset=root/'assets'/url.rsplit('/',1)[-1]
if not asset.is_file():sys.exit(22)
shutil.copyfile(asset,out)
''')
        self.env['FIXTURE_INSTALLER'] = str(ROOT/'install.sh')

    def run_installer(self, *args, entry=None, yes=True, success=True, piped=False):
        command=['bash',str(entry or ROOT/'install.sh')]
        if piped: command=['bash','-s','--']
        command += list(args)+[self.scope,'--bin-dir',str(self.destination.parent)]
        if yes:command.append('--yes')
        result=subprocess.run(command,cwd=self.root,env=self.env,input=(entry or ROOT/'install.sh').read_text() if piped else '',text=True,capture_output=True,timeout=15)
        self.assertEqual(result.returncode == 0, success, result.stdout+result.stderr)
        return result

    def asset(self, name, content=BINARY):
        path=self.root/'assets'/name
        if name.endswith('.tar.gz'):
            with tarfile.open(path,'w:gz') as archive:
                info=tarfile.TarInfo('installmon');info.mode=0o755
                data=content.encode();info.size=len(data);archive.addfile(info,io.BytesIO(data))
                other=tarfile.TarInfo('../../outside-file');other.size=4
                archive.addfile(other,io.BytesIO(b'nope'))
        else:path.write_text(content)
        manifest=self.root/'assets/SHA256SUMS'
        with manifest.open('a') as output:output.write(hashlib.sha256(path.read_bytes()).hexdigest()+'  '+name+'\n')
        return path

    def actions(self):
        file=self.root/'actions'
        return [json.loads(line) for line in file.read_text().splitlines()] if file.exists() else []

    def test_local_binary_install_wrapper_and_cleanup(self):
        self.run_installer('--binary',str(self.binary),entry=ROOT/'scripts/install.sh')
        self.assertEqual(self.destination.read_bytes(),self.binary.read_bytes())
        self.assertEqual(self.destination.stat().st_mode & 0o777,0o755)
        self.assertFalse((self.root/'requests').exists())
        self.assertEqual(list((self.root/'work').iterdir()),[])

    def test_checkout_defaults_to_locked_source_build(self):
        self.run_installer()
        self.assertIn('--locked',(self.root/'cargo-called').read_text())
        self.assertIn('--message-format=json-render-diagnostics',(self.root/'cargo-called').read_text())
        self.assertFalse((self.root/'requests').exists())

    def test_binary_update_replaces_a_running_executable_atomically(self):
        # Use a real standalone executable: some coreutils builds dispatch using
        # /proc/self/exe and reject a renamed sleep even with the original argv[0].
        subprocess.run(['cc','-x','c','-o',str(self.destination),'-'],
                       input='#include <unistd.h>\nint main(void) { sleep(30); return 0; }\n',
                       text=True,capture_output=True,check=True,timeout=15)
        process=subprocess.Popen([str(self.destination)])
        self.addCleanup(lambda: process.poll() is None and process.terminate())
        try:
            self.run_installer('update','--binary',str(self.binary))
            self.assertIsNone(process.poll())
            self.assertEqual(self.destination.read_bytes(),self.binary.read_bytes())
        finally:process.terminate();process.wait(timeout=5)

    def test_release_checksum_and_tar_fallback(self):
        self.asset('installmon-v9.0.0-x86_64-unknown-linux-gnu.tar.gz','#!/bin/sh\nexit 1\n')
        self.asset('installmon-v9.0.0-x86_64-unknown-linux-musl.tar.gz')
        self.run_installer('--release')
        self.assertEqual(self.destination.read_text(),BINARY)
        self.assertFalse((self.root/'outside-file').exists())
        self.assertFalse((self.root/'cargo-called').exists())

    def test_versioned_standalone_binary_is_preferred_to_archive(self):
        self.asset('installmon-v9.0.0-x86_64-unknown-linux-gnu')
        self.asset('installmon-v9.0.0-x86_64-unknown-linux-gnu.tar.gz')
        self.run_installer('--release')
        self.assertEqual(self.destination.read_bytes(),self.binary.read_bytes())
        self.assertNotIn('.tar.gz',(self.root/'requests').read_text())

    def test_standalone_gnu_can_fall_back_to_standalone_musl(self):
        self.asset('installmon-v9.0.0-x86_64-unknown-linux-gnu','#!/bin/sh\nexit 1\n')
        self.asset('installmon-v9.0.0-x86_64-unknown-linux-musl')
        self.run_installer('--release')
        self.assertEqual(self.destination.read_bytes(),self.binary.read_bytes())
        self.assertNotIn('.tar.gz',(self.root/'requests').read_text())

    def test_legacy_standalone_asset_and_pinned_version(self):
        self.asset('installmon-linux-x86_64')
        self.run_installer('--version','v9.0.0')
        self.assertNotIn('/releases/latest',(self.root/'requests').read_text())

    def test_missing_manifest_keeps_existing_binary(self):
        self.destination.write_text('old binary')
        self.run_installer('--release',success=False)
        self.assertEqual(self.destination.read_text(),'old binary')

    def test_checksum_mismatch_keeps_existing_binary(self):
        asset=self.asset('installmon-linux-x86_64');asset.write_text('changed')
        self.destination.write_text('old binary')
        result=self.run_installer('--release',success=False)
        self.assertIn('Checksum mismatch',result.stderr)
        self.assertEqual(self.destination.read_text(),'old binary')

    def test_manifest_requires_exact_asset_names(self):
        self.asset('installmon-linux-x86_64.backup')
        self.run_installer('--release',success=False)
        self.assertFalse(self.destination.exists())

    def test_build_failure_and_service_preflight_keep_existing_binary(self):
        self.destination.write_text('old binary')
        self.env['FIXTURE_BUILD_FAIL']='1'
        self.run_installer('--source',success=False)
        self.assertEqual(self.destination.read_text(),'old binary')
        self.env.pop('FIXTURE_BUILD_FAIL');self.env['FIXTURE_OLD_BINARY']='1'
        self.run_installer('--binary',str(self.binary),'--service',success=False)
        self.assertEqual(self.destination.read_text(),'old binary')

    def test_service_is_opt_in_and_running_service_is_restarted(self):
        self.run_installer('--binary',str(self.binary))
        self.assertEqual(self.actions(),[])
        self.env['FIXTURE_RUNNING']='1'
        self.run_installer('--binary',str(self.binary),'--service')
        self.assertEqual(self.actions(),[['--system','service','restart']] if self.scope=='--system' else [['service','restart']])

    def test_service_failure_is_reported_after_binary_install(self):
        self.env['FIXTURE_SERVICE_FAIL']='1'
        result=self.run_installer('--binary',str(self.binary),'--service',success=False)
        self.assertIn('Binary installed at',result.stderr)
        self.assertTrue(self.destination.is_file())

    @unittest.skipIf(os.geteuid()==0,'Uninstall fixtures must not touch root system service paths')
    def test_uninstall_only_selected_copy_and_preserve_history(self):
        self.run_installer('--binary',str(self.binary))
        other=self.root/'home/.local/bin/installmon';other.parent.mkdir(parents=True);other.write_text('other copy')
        data=self.root/'home/data/installmon';data.mkdir(parents=True);(data/'installmon.db').write_text('history')
        self.run_installer('uninstall')
        self.assertFalse(self.destination.exists())
        self.assertEqual(other.read_text(),'other copy')
        self.assertEqual((data/'installmon.db').read_text(),'history')
        self.assertFalse((self.root/'requests').exists())

    def test_headless_requires_yes_and_conflicting_options_fail(self):
        self.run_installer('--binary',str(self.binary),yes=False,success=False)
        self.run_installer('--source','--release',success=False)
        self.run_installer('install','uninstall',success=False)
        self.assertFalse(self.destination.exists())

    def test_piped_installer_and_standalone_bootstrap_forward_arguments(self):
        self.run_installer('--binary',str(self.binary),piped=True)
        wrapper=self.root/'downloaded-wrapper.sh';shutil.copyfile(ROOT/'scripts/install.sh',wrapper)
        self.run_installer('--binary',str(self.binary),entry=wrapper,piped=True)
        self.assertEqual(self.destination.read_text(),BINARY)
        self.assertEqual(list((self.root/'work').iterdir()),[])

    def test_musl_host_does_not_try_gnu_assets(self):
        executable(self.root/'tools/ldd', '#!/bin/sh\necho "musl libc"\nexit 1\n')
        self.asset('installmon-v9.0.0-x86_64-unknown-linux-gnu.tar.gz')
        self.asset('installmon-v9.0.0-x86_64-unknown-linux-musl.tar.gz')
        self.run_installer('--release')
        self.assertNotIn('unknown-linux-gnu.tar.gz',(self.root/'requests').read_text())

    def test_duplicate_checksum_entries_are_rejected(self):
        self.asset('installmon-linux-x86_64')
        manifest=self.root/'assets/SHA256SUMS';manifest.write_text(manifest.read_text()*2)
        self.run_installer('--release',success=False)
        self.assertFalse(self.destination.exists())

    def test_system_install_passes_system_scope_to_service(self):
        self.scope='--system'
        self.run_installer('--binary',str(self.binary),'--service')
        self.assertEqual(self.actions(),[['--system','service','setup']])

    def test_headless_launch_and_invalid_version_are_rejected(self):
        self.run_installer('--binary',str(self.binary),'--launch',success=False)
        self.run_installer('--version','../../invalid',success=False)
        self.assertFalse(self.destination.exists())

    def run_interactive(self, arguments, responses, piped=False, entry=None, cwd=None):
        import errno, fcntl, pty, select, struct, termios, time
        pid, master=pty.fork()
        if pid==0:
            environment=dict(self.env,CI='',NON_INTERACTIVE='false',FIXTURE_INSTALLER=str(entry or ROOT/'install.sh'))
            os.chdir(cwd or self.root)
            if piped:
                command=['bash','-c','cat "$FIXTURE_INSTALLER" | bash -s -- "$@"','fixture',*arguments]
            else:
                command=['bash',str(entry or ROOT/'install.sh'),*arguments]
            os.execvpe('bash',command,environment)
        fcntl.ioctl(master,termios.TIOCSWINSZ,struct.pack('HHHH',24,100,0,0))
        output=bytearray();sent=0;offset=0;exited=False
        try:
            end=time.monotonic()+45
            while time.monotonic()<end:
                if select.select([master],[],[],.05)[0]:
                    try:
                        chunk=os.read(master,65536)
                    except OSError as error:
                        if error.errno!=errno.EIO:raise
                        chunk=b''
                    output.extend(chunk)
                if sent<len(responses):
                    prompt,reply=responses[sent]
                    if prompt.encode() in output[offset:]:
                        os.write(master,(reply+'\n').encode());sent+=1;offset=len(output)
                result,status=os.waitpid(pid,os.WNOHANG)
                if result==pid:
                    exited=True
                    break
            self.assertTrue(exited,'Interactive installer timed out: '+output.decode(errors='replace'))
            self.assertEqual(os.waitstatus_to_exitcode(status),0,output.decode(errors='replace'))
            self.assertEqual(sent,len(responses),output.decode(errors='replace'))
            return output.decode(errors='replace')
        finally:
            if not exited:
                os.killpg(pid,15);os.waitpid(pid,0)
            os.close(master)

    @unittest.skipIf(os.geteuid()==0,'Interactive fixture uses unprivileged user scope')
    def test_piped_interactive_prompts_and_launch_use_the_terminal(self):
        self.run_interactive(['--binary',str(self.binary),'--user','--bin-dir',str(self.destination.parent),'--launch'],
                             [('Enable background monitoring?','NO'),('Proceed?','YES')],piped=True)
        self.assertEqual(self.actions(),[['tui']])
        self.assertEqual(list((self.root/'work').iterdir()),[])

    @unittest.skipIf(os.geteuid()==0,'Interactive fixture uses unprivileged user scope')
    def test_numbered_install_retries_invalid_choices_and_confirmations(self):
        output=self.run_interactive([], [('Choose a number','install'),('Choose a number',''),
                                         ('Choose a number',''),('Choose a number','user'),('Choose a number','1'),
                                         ('Enable background monitoring?','maybe'),
                                         ('Enable background monitoring?','no'),('Proceed?','yes')])
        self.assertIn('Enter a number from 1 to 4.',output)
        self.assertIn('Enter a number from 1 to 2.',output)
        self.assertIn('Enter y or n (yes or no).',output)
        self.assertEqual((self.root/'home/.local/bin/installmon').read_bytes(),self.binary.read_bytes())
        self.assertEqual(self.actions(),[])

    @unittest.skipIf(os.geteuid()==0,'Interactive fixture uses unprivileged user scope')
    def test_numbered_update_accepts_default_scope_and_confirmations(self):
        destination=self.root/'home/.local/bin/installmon'
        destination.parent.mkdir(parents=True)
        destination.write_text('old copy')
        self.run_interactive([], [('Choose a number','2'),('Choose a number',''),('Choose a number',''),
                                  ('Enable background monitoring?',''),('Proceed?','')])
        self.assertEqual(destination.read_bytes(),self.binary.read_bytes())
        self.assertEqual(self.actions(),[])

    def test_numbered_system_scope_and_yes_enable_monitoring(self):
        self.run_interactive(['--binary',str(self.binary),'--bin-dir',str(self.destination.parent)],
                             [('Choose a number','2'),('Enable background monitoring?','YeS'),('Proceed?','y')])
        self.assertEqual(self.destination.read_bytes(),self.binary.read_bytes())
        self.assertEqual(self.actions(),[['--system','service','setup']])

    def test_numbered_exit_has_no_side_effects(self):
        self.run_interactive([], [('Choose a number','4')])
        self.assertFalse((self.root/'cargo-called').exists())
        self.assertFalse((self.root/'requests').exists())
        self.assertFalse((self.root/'home/.local/bin/installmon').exists())

    @unittest.skipIf(os.geteuid()==0,'Interactive fixture uses unprivileged user scope')
    def test_numbered_uninstall_defaults_to_cancel(self):
        destination=self.root/'home/.local/bin/installmon'
        destination.parent.mkdir(parents=True)
        destination.write_bytes(self.binary.read_bytes());destination.chmod(0o755)
        self.run_interactive([], [('Choose a number','3'),('Choose a number','1'),
                                  ('Remove this installation?','')])
        self.assertTrue(destination.exists())
        self.assertEqual(self.actions(),[])

    @unittest.skipIf(os.geteuid()==0,'Interactive fixture uses unprivileged user scope')
    def test_numbered_uninstall_accepts_full_yes(self):
        destination=self.root/'home/.local/bin/installmon'
        destination.parent.mkdir(parents=True)
        destination.write_bytes(self.binary.read_bytes());destination.chmod(0o755)
        self.run_interactive([], [('Choose a number','3'),('Choose a number','1'),
                                  ('Remove this installation?','YES')])
        self.assertFalse(destination.exists())
        self.assertEqual(self.actions(),[['service','uninstall']])

    def test_checkout_can_select_architecture_matched_github_release(self):
        executable(self.root/'tools/uname', '#!/bin/sh\ncase "$1" in -s) echo Linux;; -m) echo aarch64;; esac\n')
        self.asset('installmon-v9.0.0-aarch64-unknown-linux-gnu.tar.gz')
        output=self.run_interactive([self.scope,'--bin-dir',str(self.destination.parent)],
                                    [('Choose a number','2'),('Enable background monitoring?','n'),('Proceed?','y')])
        self.assertIn('Build from checkout (optimized release)',output)
        self.assertIn('Download GitHub release (aarch64)',output)
        self.assertIn('installmon-v9.0.0-aarch64-unknown-linux-gnu.tar.gz',(self.root/'requests').read_text())
        self.assertFalse((self.root/'cargo-called').exists())
        self.assertEqual(self.destination.read_bytes(),self.binary.read_bytes())

    def test_outside_checkout_offers_only_release_and_cancel(self):
        entry=self.root/'downloaded-install.sh';entry.write_text((ROOT/'install.sh').read_text())
        # A generic Rust project is not an InstallMon source checkout.
        (self.root/'Cargo.toml').write_text('[workspace]\n')
        self.asset('installmon-v9.0.0-x86_64-unknown-linux-musl.tar.gz')
        output=self.run_interactive([self.scope,'--bin-dir',str(self.destination.parent)],
                                    [('Choose a number','1'),('Enable background monitoring?','n'),('Proceed?','y')],entry=entry)
        self.assertIn('No InstallMon checkout found',output)
        self.assertIn('Download GitHub release (x86_64)',output)
        self.assertNotIn('Build from checkout',output)
        self.assertFalse((self.root/'cargo-called').exists())
        self.assertEqual(self.destination.read_bytes(),self.binary.read_bytes())

    def test_unattended_outside_checkout_defaults_to_release(self):
        entry=self.root/'downloaded-install.sh';entry.write_text((ROOT/'install.sh').read_text())
        self.asset('installmon-v9.0.0-x86_64-unknown-linux-gnu.tar.gz')
        self.run_installer(entry=entry)
        self.assertFalse((self.root/'cargo-called').exists())
        self.assertIn('/releases/latest',(self.root/'requests').read_text())
        self.assertEqual(self.destination.read_bytes(),self.binary.read_bytes())

    def test_piped_script_detects_checkout_from_nested_directory(self):
        checkout=self.root/'repo';nested=checkout/'crates/cli'
        nested.mkdir(parents=True)
        (checkout/'Cargo.toml').write_text('[workspace]\n')
        (nested/'Cargo.toml').write_text('[package]\nname = "installmon-cli"\n')
        executable(self.root/'tools/git', '#!/bin/sh\nprintf "%s/repo\\n" "$FIXTURE_ROOT"\n')
        output=self.run_interactive([self.scope,'--bin-dir',str(self.destination.parent)],
                                    [('Choose a number','1'),('Enable background monitoring?','n'),('Proceed?','y')],
                                    piped=True,cwd=nested)
        self.assertIn(str(checkout),output)
        self.assertIn('--manifest-path '+str(checkout/'Cargo.toml'),(self.root/'cargo-called').read_text())
        self.assertFalse((self.root/'requests').exists())

    def test_source_menu_cancellation_does_not_build_or_download(self):
        entry=self.root/'downloaded-install.sh';entry.write_text((ROOT/'install.sh').read_text())
        for script,choice in [(ROOT/'install.sh','3'),(entry,'2')]:
            with self.subTest(entry=script):
                self.run_interactive([self.scope,'--bin-dir',str(self.destination.parent)],
                                     [('Choose a number',choice)],entry=script)
                self.assertFalse((self.root/'requests').exists())
                self.assertFalse((self.root/'cargo-called').exists())
                self.assertFalse(self.destination.exists())

    def test_unsupported_release_architecture_still_offers_source_build(self):
        executable(self.root/'tools/uname', '#!/bin/sh\ncase "$1" in -s) echo Linux;; -m) echo riscv64;; esac\n')
        output=self.run_interactive([self.scope,'--bin-dir',str(self.destination.parent)],
                                    [('Choose a number','1'),('Enable background monitoring?','n'),('Proceed?','y')])
        self.assertIn('No published release binaries for riscv64',output)
        self.assertNotIn('Download GitHub release',output)
        self.assertTrue((self.root/'cargo-called').exists())
        self.assertFalse((self.root/'requests').exists())

    def test_unsupported_release_architecture_fails_before_network_or_replacement(self):
        executable(self.root/'tools/uname', '#!/bin/sh\ncase "$1" in -s) echo Linux;; -m) echo riscv64;; esac\n')
        self.destination.write_text('old copy')
        result=self.run_installer('--release',success=False)
        self.assertIn('No release binary for riscv64',result.stderr)
        self.assertEqual(self.destination.read_text(),'old copy')
        self.assertFalse((self.root/'requests').exists())

    def test_explicit_source_flags_skip_source_menu(self):
        output=self.run_interactive(['--source',self.scope,'--bin-dir',str(self.destination.parent)],
                                    [('Enable background monitoring?','n'),('Proceed?','y')])
        self.assertNotIn('Choose installation source:',output)
        self.assertTrue((self.root/'cargo-called').exists())

    def test_explicit_release_version_skips_source_menu_and_latest_api(self):
        self.asset('installmon-v9.0.0-x86_64-unknown-linux-gnu.tar.gz')
        output=self.run_interactive(['--version','v9.0.0',self.scope,'--bin-dir',str(self.destination.parent)],
                                    [('Enable background monitoring?','n'),('Proceed?','y')])
        self.assertNotIn('Choose installation source:',output)
        self.assertFalse((self.root/'cargo-called').exists())
        self.assertNotIn('/releases/latest',(self.root/'requests').read_text())

    def test_packaging_uses_existing_binary_without_modifying_it(self):
        self.env['INSTALLMON_DIST_DIR']=str(self.root/'dist')
        before=hashlib.sha256(self.binary.read_bytes()).hexdigest()
        # Packaging includes filesystem copies and compression on shared CI runners.
        result=subprocess.run(['bash',str(ROOT/'scripts/build-release.sh'),'x86_64-unknown-linux-gnu','v9.0.0',str(self.binary)],env=self.env,capture_output=True,text=True,timeout=60)
        self.assertEqual(result.returncode,0,result.stderr)
        archive=self.root/'dist/installmon-v9.0.0-x86_64-unknown-linux-gnu.tar.gz'
        with tarfile.open(archive) as file:
            self.assertIn('install.sh',file.getnames());self.assertIn('docs/README.md',file.getnames())
            self.assertEqual(file.extractfile('installmon').read().decode(),BINARY)
        standalone=archive.with_suffix('').with_suffix('')
        self.assertEqual(standalone.read_bytes(),self.binary.read_bytes())
        self.assertEqual(standalone.stat().st_mode & 0o777,0o755)
        for asset in [archive,standalone]:
            digest,name=Path(str(asset)+'.sha256').read_text().split()
            self.assertEqual(name,asset.name)
            self.assertEqual(digest,hashlib.sha256(asset.read_bytes()).hexdigest())
        self.assertEqual(hashlib.sha256(self.binary.read_bytes()).hexdigest(),before)
        self.assertFalse((self.root/'cargo-called').exists())


if __name__=='__main__':unittest.main()
