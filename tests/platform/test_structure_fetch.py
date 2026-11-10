"""Archive metadata, limits and persistence without network access."""
import importlib.util
import io
import json
from pathlib import Path
import tempfile
import unittest
ROOT=Path(__file__).resolve().parents[2]
spec=importlib.util.spec_from_file_location("structure_fetch",ROOT/"src/structure_fetch.py")
fetcher=importlib.util.module_from_spec(spec);spec.loader.exec_module(fetcher)
CIF=b"data_TEST\nloop_\n_atom_site.id\n_atom_site.Cartn_x\n1 0.0\n"
class Response(io.BytesIO):
    def __init__(self,data,headers=None):super().__init__(data);self.headers=headers or {}
class Downloads(unittest.TestCase):
    def test_ids_are_unambiguous_and_paths_are_rejected(self):
        self.assertEqual(fetcher.identifier("1ubq"),("rcsb","1UBQ",None))
        self.assertEqual(fetcher.identifier("P69905"),("alphafold","P69905",None))
        self.assertEqual(fetcher.identifier("AF-P69905-F1"),("alphafold","P69905","AF-P69905-F1"))
        for value in ("../x","ABCD","1ABC.cif","0ABC","P69905/../x","https://evil.example"):
            with self.assertRaises(ValueError):fetcher.identifier(value)
    def test_rcsb_download_is_persistent_content_addressed_and_failure_keeps_it(self):
        with tempfile.TemporaryDirectory() as root:
            first=fetcher.fetch("1ubq",root,lambda *a,**kw:Response(CIF))
            second=fetcher.fetch("1ubq",root,lambda *a,**kw:Response(CIF+b"# corrected\n"))
            self.assertNotEqual(first["path"],second["path"])
            self.assertEqual(Path(first["path"]).read_bytes(),CIF)
            with self.assertRaises(ValueError):fetcher.fetch("1ubq",root,lambda *a,**kw:Response(b"<html>error</html>"))
            self.assertTrue(Path(first["path"]).is_file())
            self.assertFalse(list(Path(root).glob(".fetch-*")))
    def test_alphafold_uses_metadata_urls_and_exact_fragment_selection(self):
        models=[dict(entryId="AF-P69905-F1",latestVersion=99,cifUrl="https://alphafold.ebi.ac.uk/files/AF-P69905-F1-model_v99.cif")]
        urls=[]
        def open_url(request,**kw):
            urls.append(request.full_url)
            return Response(json.dumps(models).encode() if "/api/" in request.full_url else CIF)
        with tempfile.TemporaryDirectory() as root:
            result=fetcher.fetch("P69905",root,open_url)
            self.assertEqual(result["provider"],"alphafold")
            self.assertEqual(result["metadata"]["latestVersion"],99)
            self.assertTrue(urls[-1].endswith("_v99.cif"))
            models.append(dict(entryId="AF-P69905-F2",cifUrl="https://alphafold.ebi.ac.uk/files/AF-P69905-F2-model_v99.cif"))
            with self.assertRaises(ValueError):fetcher.fetch("P69905",root,open_url)
            self.assertTrue(fetcher.fetch("AF-P69905-F2",root,open_url)["url"].endswith("F2-model_v99.cif"))
    def test_canonical_accession_and_explicit_isoforms(self):
        self.assertEqual(fetcher.identifier('AF-P78369-2-F1'),('alphafold','P78369-2','AF-P78369-2-F1'))
        self.assertEqual(fetcher.identifier('P78369-2'),('alphafold','P78369-2',None))
        models=[dict(entryId='AF-P78369-F1',uniprotAccession='P78369',cifUrl='https://alphafold.ebi.ac.uk/files/AF-P78369-F1-model_v6.cif'),dict(entryId='AF-P78369-2-F1',uniprotAccession='P78369-2',cifUrl='https://alphafold.ebi.ac.uk/files/AF-P78369-2-F1-model_v6.cif')]
        def open_url(request,**kw):return Response(json.dumps(models).encode() if '/api/' in request.full_url else CIF)
        with tempfile.TemporaryDirectory() as root:
            canonical=fetcher.fetch('P78369',root,open_url)
            self.assertEqual(canonical['metadata']['uniprotAccession'],'P78369')
            isoform=fetcher.fetch('AF-P78369-2-F1',root,open_url)
            self.assertEqual(isoform['metadata']['uniprotAccession'],'P78369-2')
            with self.assertRaisesRegex(ValueError,'No AlphaFold DB prediction'):
                fetcher.fetch('AF-P78369-9-F1',root,open_url)

    def test_sizes_and_non_service_urls_are_rejected(self):
        with self.assertRaises(ValueError):fetcher.read_bounded(Response(b"abc"),2)
        with self.assertRaises(ValueError):fetcher.read_bounded(Response(b"",{"Content-Length":"999"}),2)
        for url in ("http://alphafold.ebi.ac.uk/x","https://evil.example/x","file:///etc/passwd","https://user@alphafold.ebi.ac.uk/x"):
            with self.assertRaises(ValueError):fetcher.trusted_url(url)
        self.assertTrue(fetcher.valid_cif(CIF));self.assertFalse(fetcher.valid_cif(b"<html/>"))
