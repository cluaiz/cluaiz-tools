"""Run one approved project operation in the Engine-selected working directory."""
import json
import os
from pathlib import Path, PureWindowsPath
import shutil
import subprocess
import sys
import tempfile


def target(name):
    # A Windows filename cannot contain a double quote. Remove one matching
    # wrapper before validating the entire path, including traversal and links.
    if os.name == 'nt' and isinstance(name, str) and len(name) >= 2 and name[0] == name[-1] == '"':
        name = name[1:-1]
    if not isinstance(name, str) or not name or ':' in name or PureWindowsPath(name).root:
        raise ValueError('Use a project-relative path.')
    root = Path.cwd().resolve()
    item = root
    for part in Path(name).parts:
        if part == '..' or part.lower() in {'.git', '.env'} or part.lower().endswith('.env'):
            raise ValueError('Choose a project source file.')
        item = item / part
        if item.is_symlink() or getattr(item, 'is_junction', lambda: False)():
            raise ValueError('Links are not supported.')
    if not item.resolve().is_relative_to(root):
        raise ValueError('Outside the project.')
    return item


def operate(data):
    fn = data['_fn']
    if fn in ('project_build', 'project_build_in', 'project_terminal'):
        if fn == 'project_build':
            if data.get('folder', '.') not in ('', '.'):
                raise ValueError('Call project_build with {} for the open project.')
            cwd = Path.cwd()
        else:
            cwd = target(data.get('folder', '.'))
            if fn == 'project_build_in' and cwd == Path.cwd():
                raise ValueError('Specify the requested subfolder.')
        if not cwd.is_dir():
            raise ValueError('Folder not found. Use a path relative to the open project.')
        if fn != 'project_terminal' and not (cwd / 'package.json').is_file():
            raise ValueError('No package.json in this folder. Check the project before building.')
        args = data['argv'] if fn == 'project_terminal' else ['npm', 'run', 'build']
        if not isinstance(args, list) or not args or not all(isinstance(a, str) for a in args):
            raise ValueError('Supply a program and arguments as a list.')
        if args[0] == 'python3':
            args = ['python', *args[1:]]
        if args[0] not in ('npm', 'node', 'python', 'git', 'cargo'):
            raise ValueError('Use npm, node, python, git or cargo.')
        if os.name == 'nt' and args[0] == 'npm' and any(
                not all(c.isalnum() or c in '._-/:@+=' for c in a) for a in args[1:]):
            raise ValueError('Unsupported npm argument.')
        # Many Linux and macOS systems have only python3: the Python that runs this file is one that works
        exe = sys.executable if args[0] == 'python' else shutil.which(
            args[0] + ('.cmd' if os.name == 'nt' and args[0] == 'npm' else ''))
        if not exe or Path(exe).resolve().is_relative_to(Path.cwd().resolve()):
            raise ValueError('A system installation of the program is required.')
        with tempfile.TemporaryFile() as output:
            result = subprocess.run([exe, *args[1:]], cwd=cwd, stdin=subprocess.DEVNULL,
                                    stdout=output, stderr=subprocess.STDOUT)
            output.seek(max(0, output.tell() - 6000))
            print(output.read(6000).decode('utf-8', 'replace'))
        return result.returncode
    path = target(data['path'])
    if fn == 'project_write':
        content = data['content'].encode('utf-8')
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open('xb') as stream:
            stream.write(content)
    elif fn in ('project_read', 'project_edit'):
        if not path.is_file() or path.stat().st_size > 1024 * 1024:
            raise ValueError('Expected a text file up to 1 MiB.')
        raw = path.read_bytes()
        text = raw.decode('utf-8')
        if '\x00' in text:
            raise ValueError('Expected a text file.')
        if fn == 'project_read':
            start = int(data.get('offset', 0))
            if start < 0:
                raise ValueError('Use a non-negative character offset.')
            print(json.dumps(dict(path=data['path'], text=text[start:start+6000], total=len(text))))
            return 0
        old = data['old']
        if not old or text.count(old) != 1:
            raise ValueError('Read the file and supply one unique exact match.')
        content = text.replace(old, data['new'], 1).encode('utf-8')
        with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as tmp:
            replacement = Path(tmp.name)
            tmp.write(content)
        try:
            shutil.copymode(path, replacement)
            if path.read_bytes() != raw:
                raise ValueError('File changed. Read again.')
            os.replace(replacement, path)
        finally:
            replacement.unlink(missing_ok=True)
    else:
        raise ValueError('Unknown project operation.')
    if path.read_bytes() != content:
        raise ValueError('File changed during verification.')
    print(json.dumps(dict(path=data['path'], bytes=len(content))))
    return 0


if __name__ == '__main__':
    try:
        sys.exit(operate(json.loads(Path(sys.argv[1]).read_text(encoding='utf-8'))))
    except (OSError, KeyError, ValueError, TypeError, AttributeError) as exc:
        sys.exit(str(exc))
