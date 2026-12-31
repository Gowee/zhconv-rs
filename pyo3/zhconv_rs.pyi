from typing import Optional, Union, Literal, Sequence, Tuple, TextIO

# TODO: case-insensitive literal
ZhVariant = Union[
    Literal["zh"],  # dummy for nothing
    Literal["zh-Hant"],
    Literal["zh-Hans"],
    Literal["zh-TW"],
    Literal["zh-HK"],
    Literal["zh-MO"],
    Literal["zh-CN"],
    Literal["zh-SG"],
    Literal["zh-MY"],
    Literal["zh-hant"],
    Literal["zh-hans"],
    Literal["zh-tw"],
    Literal["zh-hk"],
    Literal["zh-mo"],
    Literal["zh-cn"],
    Literal["zh-sg"],
    Literal["zh-my"],
]

def zhconv(
    text: str, target: ZhVariant, /, wikitext: Optional[bool] = False
) -> str:
    pass

class ZhConverter:
    def __call__(self, text: str) -> str: ...

def make_converter(
    base: Optional[Union[ZhVariant, Literal[""]]],
    pairs: Union[Sequence[Tuple[str, str]], str, TextIO],
    /,
) -> ZhConverter:
    pass

def normalize_cjk_compat(text: str, /) -> str:
    pass

def is_hans(text: str, /) -> bool:
    pass

def is_hans_confidence(text: str, /) -> float:
    pass

def infer_variant(text: str, /) -> ZhVariant:
    pass

def infer_variant_confidence(text: str, /) -> Sequence[Tuple[ZhVariant, float]]:
    pass
