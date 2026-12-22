from shop import __version__


def pytest_report_header() -> str:
    return f"shop {__version__}"
