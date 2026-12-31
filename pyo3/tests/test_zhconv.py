import ast
import inspect
import io
from pathlib import Path
import unittest

import zhconv_rs

STUB_PATH = Path(__file__).resolve().parents[1] / "zhconv_rs.pyi"


def _stub_signature(node: ast.FunctionDef):
    args = node.args
    if args.vararg is not None or args.kwarg is not None:
        raise AssertionError(f"Unsupported varargs/kwargs in stub {node.name}")

    all_pos = list(args.posonlyargs) + list(args.args)
    defaults = [inspect.Parameter.empty] * (len(all_pos) - len(args.defaults)) + [
        ast.literal_eval(d) for d in args.defaults
    ]
    params = []
    for i, arg in enumerate(all_pos):
        kind = (
            inspect.Parameter.POSITIONAL_ONLY
            if i < len(args.posonlyargs)
            else inspect.Parameter.POSITIONAL_OR_KEYWORD
        )
        params.append((arg.arg, kind, defaults[i]))
    for arg, d in zip(args.kwonlyargs, args.kw_defaults):
        default = inspect.Parameter.empty if d is None else ast.literal_eval(d)
        params.append((arg.arg, inspect.Parameter.KEYWORD_ONLY, default))
    return params


def _runtime_signature(obj):
    sig = inspect.signature(obj)
    return [(p.name, p.kind, p.default) for p in sig.parameters.values()]


class TestZhconvPyO3(unittest.TestCase):
    def test_pyi_stub_matches_runtime(self):
        tree = ast.parse(STUB_PATH.read_text(encoding="utf-8"))
        stub_funcs = {
            node.name: _stub_signature(node)
            for node in tree.body
            if isinstance(node, ast.FunctionDef)
        }
        stub_classes = {
            node.name: {
                item.name: _stub_signature(item)
                for item in node.body
                if isinstance(item, ast.FunctionDef)
            }
            for node in tree.body
            if isinstance(node, ast.ClassDef)
        }

        public_attrs = {}
        for name in dir(zhconv_rs):
            if name.startswith("_"):
                continue
            value = getattr(zhconv_rs, name)
            if inspect.ismodule(value):
                continue
            public_attrs[name] = value

        runtime_funcs = {
            name: val
            for name, val in public_attrs.items()
            if callable(val) and not inspect.isclass(val)
        }
        runtime_classes = {
            name: val for name, val in public_attrs.items() if inspect.isclass(val)
        }

        self.assertEqual(set(stub_funcs), set(runtime_funcs))
        for name, expected in stub_funcs.items():
            with self.subTest(func=name):
                self.assertEqual(_runtime_signature(runtime_funcs[name]), expected)

        self.assertEqual(set(stub_classes), set(runtime_classes))
        for cls_name, methods in stub_classes.items():
            cls = runtime_classes[cls_name]
            for method_name, expected in methods.items():
                with self.subTest(cls=cls_name, method=method_name):
                    self.assertTrue(hasattr(cls, method_name))
                    method = getattr(cls, method_name)
                    if (
                        method_name == "__call__"
                        and getattr(method, "__text_signature__", None)
                        == "($self, /, *args, **kwargs)"
                    ):
                        # CPython tp_call slot wrappers do not expose PyO3's signature;
                        # test_make_converter_runtime asserts positional/keyword calling.
                        self.assertTrue(callable(method))
                        continue
                    actual = _runtime_signature(method)
                    if (
                        expected
                        and expected[0][0] == "self"
                        and actual
                        and actual[0][0] in ("self", "$self")
                    ):
                        actual = actual[1:]
                        expected = expected[1:]
                    self.assertEqual(actual, expected)

    def test_zhconv_runtime(self):
        self.assertEqual(zhconv_rs.zhconv("天干物燥 小心火烛", "zh-tw"), "天乾物燥 小心火燭")

        sample = "text -{zh-tw:鼠麴草;zh-cn:香茅}-"
        default_out = zhconv_rs.zhconv(sample, "zh-cn")
        self.assertIn("-{zh-tw:", default_out)
        self.assertIn("}-", default_out)
        self.assertNotEqual(default_out, "text 香茅")

        self.assertEqual(zhconv_rs.zhconv(sample, "zh-cn", wikitext=True), "text 香茅")
        self.assertEqual(zhconv_rs.zhconv(sample, "zh-cn", True), "text 香茅")
        self.assertEqual(zhconv_rs.zhconv(sample, "zh-cn", wikitext=None), default_out)

        # Issue #19: empty unidirectional source must not panic
        self.assertEqual(
            zhconv_rs.zhconv("text -{H|=>zh-cn:a}- text", "zh-cn", wikitext=True),
            "text  text",
        )

        with self.assertRaises(TypeError):
            zhconv_rs.zhconv("text", "zh-invalid")

    def test_make_converter_runtime(self):
        converter = zhconv_rs.make_converter(None, [("天", "地"), ("水", "火")])
        self.assertIsInstance(converter, zhconv_rs.ZhConverter)
        self.assertEqual(converter("甘肅天水"), "甘肅地火")
        self.assertEqual(converter(text="甘肅天水"), "甘肅地火")
        with self.assertRaises(TypeError):
            converter(wrong="甘肅天水")
        with self.assertRaises(TypeError):
            converter("a", "b")

        empty_base = zhconv_rs.make_converter("", [("天", "地")])
        self.assertEqual(empty_base("天"), "地")

        with self.assertRaises(TypeError):
            zhconv_rs.make_converter("zh-invalid", [("天", "地")])

        from_stream = zhconv_rs.make_converter(
            "zh-hans", io.StringIO("\n# comment\n\n䖏 处\n\n")
        )
        self.assertEqual(from_stream("䖏"), "处")

    def test_helpers_runtime(self):
        self.assertEqual(zhconv_rs.normalize_cjk_compat("函數"), "函數")
        self.assertIs(zhconv_rs.is_hans("清乾隆嘉庆间刻本"), True)
        conf = zhconv_rs.is_hans_confidence("清乾隆嘉庆间刻本")
        self.assertGreaterEqual(conf, 0.0)
        self.assertLessEqual(conf, 1.0)
        self.assertIsInstance(
            zhconv_rs.infer_variant("錦字緘愁過薊水，寒衣將淚到遼城"), str
        )
        self.assertEqual(
            len(zhconv_rs.infer_variant_confidence("zhconv-rs 中文简繁及地區詞轉換")), 5
        )


if __name__ == "__main__":
    unittest.main()
